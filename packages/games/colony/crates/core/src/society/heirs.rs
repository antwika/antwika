//! What the dead leave (D-171): a dead dwarf's things, its rooms among
//! them, pass to its heirs, its living children, eldest first, each in
//! turn, or with none, its living parents; with no kin living, to the
//! colony. What the colony owed it is shared among its heirs; what it
//! owed dies with it.

/// The heirs of `dead`, by `kin`, each a parent and a child: its living
/// children; or else whoever it had one with, its living parents, or its
/// brothers and sisters (D-534), each in slot order, the eldest first.
pub fn heirs(dead: u32, kin: &[(u32, u32)], lives: &dyn Fn(u32) -> bool) -> Vec<u32> {
    let living = |of: &mut dyn Iterator<Item = u32>| -> Vec<u32> {
        let mut found: Vec<u32> = of.filter(|&slot| lives(slot)).collect();
        found.sort_unstable();
        found.dedup();
        found
    };
    let children = |parent: u32| {
        kin.iter()
            .filter(move |&&(of, _)| of == parent)
            .map(|&(_, child)| child)
    };
    let parents = |child: u32| {
        kin.iter()
            .filter(move |&&(_, of)| of == child)
            .map(|&(parent, _)| parent)
    };
    let mates = || {
        children(dead)
            .flat_map(parents)
            .filter(|&mate| mate != dead)
    };
    let siblings = || {
        parents(dead)
            .flat_map(children)
            .filter(|&sibling| sibling != dead)
    };
    // The first of these there is any of.
    [
        living(&mut children(dead)),
        living(&mut mates()),
        living(&mut parents(dead)),
        living(&mut siblings()),
    ]
    .into_iter()
    .find(|heirs| !heirs.is_empty())
    .unwrap_or_default()
}

/// Who of `heirs` takes each of `things`, in turn; none, with no heirs.
pub fn shares(things: &[u32], heirs: &[u32]) -> Vec<(u32, Option<u32>)> {
    things
        .iter()
        .enumerate()
        .map(|(at, &thing)| {
            let heir = at.checked_rem(heirs.len()).and_then(|turn| heirs.get(turn));
            (thing, heir.copied())
        })
        .collect()
}

/// What each of `heirs` takes of `owed`, the colony's debt to the dead:
/// an even share, the first the rest; nothing of a debt.
pub fn owed_shares(owed: i32, heirs: &[u32]) -> Vec<(u32, i32)> {
    let owed = owed.max(0);
    let many = i32::try_from(heirs.len()).unwrap_or(i32::MAX);
    let each = owed.checked_div(many).unwrap_or(0);
    let rest = owed.checked_rem(many).unwrap_or(0);
    heirs
        .iter()
        .enumerate()
        .map(|(at, &heir)| {
            (
                heir,
                if at == 0 {
                    each.saturating_add(rest)
                } else {
                    each
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_of_the_living_family_inherits() {
        // 1 and 2 are 5's parents; 5 is 8's and 9's; 9 is dead.
        let kin = [(1, 5), (2, 5), (5, 8), (5, 9)];
        let lives = |slot: u32| slot != 9;
        assert_eq!(heirs(5, &kin, &lives), vec![8]);
        assert_eq!(heirs(8, &kin, &lives), vec![5]);
        // Its child dead, whoever it had it with (D-534).
        assert_eq!(heirs(1, &kin, &|slot| slot != 5), vec![2]);
        // Its parents dead, its brothers and sisters.
        assert_eq!(heirs(8, &kin, &|slot| slot != 5), vec![9]);
        assert_eq!(heirs(4, &kin, &lives), Vec::<u32>::new(), "nobody's kin");
    }

    #[test]
    fn things_pass_in_turn_and_the_colonys_debt_is_shared() {
        assert_eq!(
            shares(&[10, 11, 12], &[8, 9]),
            vec![(10, Some(8)), (11, Some(9)), (12, Some(8))]
        );
        assert_eq!(shares(&[10], &[]), vec![(10, None)]);
        assert_eq!(owed_shares(7, &[8, 9]), vec![(8, 4), (9, 3)]);
        assert_eq!(owed_shares(-5, &[8]), vec![(8, 0)], "a debt dies");
        assert_eq!(owed_shares(5, &[]), vec![]);
    }
}

//! What lies between two dwarves (D-552): not only how one feels for the
//! other, but what made it so. A turn done one is remembered with whoever did
//! it, long after the chronicle has forgotten it; those who were friends once
//! and hate each other now know it; and whoever stands by, a friend of the one
//! wronged, takes sides.

use super::*;
use common_components::chronicle;

/// A turn one was done, good or `ill`: what it was, by its number in the
/// chronicle, by whom, and to whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub to: Entity,
    pub by: Entity,
    pub what: u32,
    pub ill: bool,
}

/// The turns `note` tells of: a row is one done to each of the two.
pub fn turns(note: &Note) -> impl Iterator<Item = Turn> {
    let turn = |to, by, ill| Turn {
        to,
        by,
        what: note.what,
        ill,
    };
    let (who, other) = (note.who, note.other);
    let two = match note.what {
        chronicle::ARGUED | chronicle::BRAWLED => {
            [Some(turn(who, other, true)), Some(turn(other, who, true))]
        }
        chronicle::SHOVED | chronicle::HATED => [Some(turn(who, other, true)), None],
        // One is stolen from by whom the note is of.
        chronicle::STOLE => [Some(turn(other, who, true)), None],
        // And one that another went for the life of (D-693).
        chronicle::AMBUSHED => [Some(turn(other, who, true)), None],
        // One is punished by whom the note is of (D-657).
        chronicle::PUNISHED => [Some(turn(other, who, true)), None],
        chronicle::FED | chronicle::BEFRIENDED | chronicle::COMFORTED => {
            [Some(turn(who, other, false)), None]
        }
        _ => [None, None],
    };
    two.into_iter()
        .flatten()
        .filter(|turn| turn.to != Entity::NONE && turn.by != Entity::NONE)
}

/// Whether others take sides over a turn: not over what one comes to feel.
pub fn seen(turn: &Turn) -> bool {
    // Nor over what nobody else may have seen (D-693): that is told of.
    let own = [chronicle::HATED, chronicle::BEFRIENDED, chronicle::AMBUSHED];
    !own.contains(&turn.what)
}

/// `regard` with its warmth as it is now kept among the most it ever was.
pub fn marked(regard: &mut Regard) {
    regard.best = regard.best.max(regard.warmth);
    regard.worst = regard.worst.min(regard.warmth);
}

/// `regard` with a turn more to remember, done at `now`.
pub fn turned(regard: &mut Regard, turn: &Turn, now: u32) {
    let count = if turn.ill {
        &mut regard.bad
    } else {
        &mut regard.good
    };
    *count = count.saturating_add(1);
    (regard.last, regard.when) = (turn.what, now);
}

/// Whether what is felt is let go of only every other time it would fade: a
/// feud, or a friendship, of `deep` turns and more.
pub fn lasts(regard: &Regard, deep: u32) -> bool {
    let turns = if regard.warmth < 0 {
        regard.bad
    } else {
        regard.good
    };
    deep > 0 && turns >= deep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dwarf(slot: u32) -> Entity {
        Entity::new(slot, 0)
    }

    #[test]
    fn a_turn_is_done_to_one_by_the_other_and_a_row_to_both() {
        let of = |what| {
            let note = chronicle::note(dwarf(1), what, dwarf(2), 5, 0);
            let turns = turns(&note).map(|turn| (turn.to.slot, turn.by.slot, turn.ill));
            turns.collect::<Vec<_>>()
        };
        assert_eq!(of(chronicle::ARGUED), [(1, 2, true), (2, 1, true)]);
        assert_eq!(of(chronicle::SHOVED), [(1, 2, true)]);
        assert_eq!(of(chronicle::STOLE), [(2, 1, true)]);
        assert_eq!(of(chronicle::PUNISHED), [(2, 1, true)]);
        assert_eq!(of(chronicle::AMBUSHED), [(2, 1, true)]);
        assert_eq!(of(chronicle::FED), [(1, 2, false)]);
        assert!(of(chronicle::SLIPPED).is_empty());
        let alone = chronicle::note(dwarf(1), chronicle::STOLE, Entity::NONE, 5, 0);
        assert_eq!(turns(&alone).count(), 0, "from nobody");
    }

    #[test]
    fn what_is_felt_keeps_the_most_it_was_and_what_was_done_last() {
        let mut regard = Regard {
            warmth: 300,
            ..Regard::default()
        };
        marked(&mut regard);
        let note = chronicle::note(dwarf(1), chronicle::ARGUED, dwarf(2), 5, 0);
        let row = turns(&note).next().unwrap();
        for now in 6..9 {
            turned(&mut regard, &row, now);
        }
        regard.warmth = -500;
        marked(&mut regard);
        assert_eq!((regard.best, regard.worst), (300, -500));
        assert_eq!((regard.bad, regard.good), (3, 0));
        assert_eq!((regard.last, regard.when), (chronicle::ARGUED, 8));
        assert!(lasts(&regard, 3) && !lasts(&regard, 4) && !lasts(&regard, 0));
        regard.warmth = 10;
        assert!(!lasts(&regard, 3), "nothing good was done");
        assert!(seen(&row));
    }
}

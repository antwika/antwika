//! What happened to whom (D-102): the kinds of a Note, and how a system
//! writes one only when it is news.

use crate::Note;
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;

/// Hurt: `amount` health lost to harm in a tick.
pub const HURT: u32 = 1;
/// Fell, `amount` levels (D-694).
pub const FELL: u32 = 2;
/// Died: a vital part broke.
pub const DIED: u32 = 3;
/// Cut its hand on its pick.
pub const CUT: u32 = 4;
/// Mined a tile.
pub const MINED: u32 = 5;
/// Struck gold: `amount` coins.
pub const STRUCK_GOLD: u32 = 6;
/// Was shoved by `other`.
pub const SHOVED: u32 = 7;
/// Grieved for `other`, who lies dead.
pub const GRIEVED: u32 = 8;
/// Lost `other`, a thing of its own.
pub const LOST: u32 = 9;
/// Was fed by `other`, lying spent.
pub const FED: u32 = 10;
/// Wore through a thing it worked with, of the kind numbered `amount`.
pub const WORE_OUT: u32 = 11;
/// Was born to `other`, its mother (D-146).
pub const BORN: u32 = 12;
/// Came to the colony (D-146).
pub const ARRIVED: u32 = 13;
/// Built a workshop, numbered `amount` (D-146).
pub const BUILT: u32 = 14;
/// Slipped on a wet step and fell, hurting the part it landed on, a
/// limb or a hand, `other`, by `amount` (D-217).
pub const SLIPPED: u32 = 15;
/// Broke a thing lying by it, of the kind `amount`, miserable (D-423).
pub const BROKE: u32 = 16;
/// Argued with `other`, glum (D-423).
pub const ARGUED: u32 = 17;
/// Came to be friends with `other` (D-424).
pub const BEFRIENDED: u32 = 18;
/// Came to hate `other` (D-424).
pub const HATED: u32 = 19;
/// Was seen stealing from `other`, a thing worth `amount` (D-424).
pub const STOLE: u32 = 20;
/// Was convicted of stealing from `other`, and fined `amount` (D-424).
pub const CONVICTED: u32 = 21;
/// Was struck by a roof coming down (D-518).
pub const CAVED_IN: u32 = 22;
/// Died of old age (D-523), `amount` years old.
pub const OLD_AGE: u32 = 23;
/// Its temper shifted a little with age (D-536).
pub const SET_IN_ITS_WAYS: u32 = 24;
/// Its temper shifted much with age (D-536).
pub const EMBITTERED: u32 = 25;
/// Came down with an ailment of old age (D-536).
pub const AILED: u32 = 26;
/// First saw into a grand cavern, `other`, `amount` levels high (D-538).
pub const FOUND_CAVERN: u32 = 27;
/// Was set upon by a creature, `other` (D-539).
pub const ATTACKED: u32 = 28;
/// Slew a creature, `other` (D-539).
pub const SLEW: u32 = 29;
/// Was killed by a creature, `other` (D-539).
pub const SLAIN: u32 = 30;
/// Was laid to rest under a cairn (D-541).
pub const LAID_TO_REST: u32 = 31;
/// Was voted treasurer, `amount` votes for it, after `other`, if there was
/// one (D-556).
pub const VOTED_TREASURER: u32 = 32;
/// Was voted judge, the same.
pub const VOTED_JUDGE: u32 = 33;
/// Was voted out of the judge's office, `amount` votes against it (D-556).
pub const OUSTED: u32 = 34;
/// Came to blows with `other` (D-562).
pub const BRAWLED: u32 = 35;
/// Bled to death of a deep cut that nobody had sewn (D-571).
pub const BLED: u32 = 36;
/// Bought of `other` (D-575): `amount` is a thousand for each number of the kind
/// it got, and the coins it gave, none if it gave goods.
pub const TRADED: u32 = 37;
/// Saw how much more `other` has than itself, and could not stomach it
/// (D-578).
pub const ENVIED: u32 = 38;
/// Lost an eye to a blow, for good (D-620).
pub const LOST_EYE: u32 = 39;
/// Lost a hand.
pub const LOST_HAND: u32 = 40;
/// Lost a foot.
pub const LOST_FOOT: u32 = 41;
/// Punished `other`, who stole from it, with a blow or a few (D-657).
pub const PUNISHED: u32 = 42;
/// Was comforted by `other`, a friend, after a fight that shook it (D-658).
pub const COMFORTED: u32 = 43;
/// Made up its mind to kill `other`, when nobody sees (D-693).
pub const PLOTTED: u32 = 44;
/// Crept up on `other` to kill it, and let it be, as it was not alone any more.
pub const CALLED_OFF: u32 = 45;
/// Fell upon `other` to kill it, `amount` 1 if that never saw it come.
pub const AMBUSHED: u32 = 46;
/// Killed `other`, whom it had plotted against; `amount` saw it.
pub const MURDERED: u32 = 47;
/// Was told of as the one that went for the life of `other`, by `amount` of them.
pub const ACCUSED: u32 = 48;
/// Thinks it was `other` that killed one dear to it, whether it was or not.
pub const SUSPECTED: u32 = 49;
/// Was convicted of going for the life of `other`, and is to pay `amount`.
pub const CONDEMNED: u32 = 50;
/// Was landed on by `other`, that fell from above, and hurt by `amount` (D-694).
pub const LANDED_ON: u32 = 51;

/// A note of `what` happening to `who` with `other`, on tick `when`.
#[must_use]
pub fn note(who: Entity, what: u32, other: Entity, when: u32, amount: i32) -> Note {
    Note {
        who,
        what,
        other,
        when,
        amount,
    }
}

/// Whether `notes` hold one like `like`, of the same kind about the
/// same two, written within `within` ticks before `like`: what goes on
/// for a while, grief or being fed, is written once, when it begins.
#[must_use]
pub fn known(notes: ColumnRef<'_>, like: &Note, within: u32) -> bool {
    notes
        .values
        .chunks(Note::WORDS)
        .map(Note::read)
        .any(|note| {
            note.who == like.who
                && note.what == like.what
                && note.other == like.other
                && like.when.wrapping_sub(note.when) <= within
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;

    #[test]
    fn a_like_note_of_late_is_known_and_an_old_or_other_one_is_not() {
        let (me, you) = (Entity::new(1, 0), Entity::new(2, 0));
        let held = note(me, GRIEVED, you, 100, 0);
        let notes = SparseSet::from_parts(
            u32::try_from(Note::WORDS).unwrap(),
            vec![5],
            held.to_words(),
        )
        .unwrap();
        let notes = notes.view();
        assert!(known(notes, &note(me, GRIEVED, you, 150, 0), 60));
        assert!(!known(notes, &note(me, GRIEVED, you, 161, 0), 60), "old");
        assert!(!known(notes, &note(you, GRIEVED, you, 150, 0), 60));
        assert!(!known(notes, &note(me, LOST, you, 150, 0), 60));
        assert!(!known(notes, &note(me, GRIEVED, me, 150, 0), 60));
    }
}

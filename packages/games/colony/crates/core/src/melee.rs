//! Fights of any number of bodies on any number of sides (D-584): what each may
//! do, of the moves `data/content/moves.ron` lists, by the parts it has; whom it
//! goes for; and who comes to blows with whom. What it comes to is worked out in
//! `melee`; who goes for whom among those of the wild is up to `tasks`.

use super::*;
use common_components::chronicle;

pub use content::moves;

antwika_abi::reads! {
    /// The components `melee` reads.
    pub struct MeleeReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        rest: crate::Rest,
        hand: crate::Hand,
        foot: crate::Foot,
        mouth: crate::Mouth,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        tool: crate::Tool,
        age: crate::Age,
        note: crate::Note,
        regard: crate::Regard,
        name: crate::Name,
        youth: crate::Youth,
        beast: crate::Beast,
        species: crate::Species,
        tile: crate::Tile,
        owner: crate::Owner,
    }
}

antwika_abi::writes! {
    /// The components `melee` writes, and spawns.
    pub struct MeleeWrites {
        fighter: crate::Fighter,
        harm: crate::Harm,
        shove: crate::Shove,
    }
    spawns {
        note: crate::Note,
    }
}

/// The part of a body a move is made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Any,
    Fists,
    Foot,
    Mouth,
    Hand,
    Held,
}

/// A move of a fight, as `data/content/moves.ron` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// Its number, one more than its place in the list.
    pub number: u32,
    pub by: By,
    pub reach: u32,
    pub lands: u32,
    pub after: u32,
    pub power: u32,
    pub odds: u32,
    pub wild: u32,
    pub push: u32,
    pub strikes: bool,
}

/// All of them.
pub fn all() -> impl Iterator<Item = Move> {
    (1_u32..).zip(moves::ALL).map(|(number, row)| {
        let [by, reach, lands, after, power, odds, wild, push, strikes] = *row;
        let by = match by {
            1 => By::Fists,
            2 => By::Foot,
            3 => By::Mouth,
            4 => By::Hand,
            5 => By::Held,
            _ => By::Any,
        };
        Move {
            number,
            by,
            reach,
            lands,
            after,
            power,
            odds,
            wild,
            push,
            strikes: strikes != 0,
        }
    })
}

/// The move numbered `number`, one more than its place in the list.
pub fn numbered(number: u32) -> Option<Move> {
    all().find(|it| it.number == number)
}

/// What a body has to fight with, and how it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Body {
    /// How many hands it has that work, and whether one is free; whether it has
    /// a foot, and a mouth.
    pub hands: u32,
    pub free: bool,
    pub foot: bool,
    pub mouth: bool,
    /// Whether it holds a thing to hit with, one to throw, and whether one it
    /// could take up lies by it.
    pub armed: bool,
    pub throws: bool,
    pub finds: bool,
    /// How far off the one it is at is, in tiles, and whether it may strike yet.
    pub apart: u32,
    pub ready: bool,
}

impl Body {
    /// Whether it can make the move `it` where it stands, once it is ready to.
    #[must_use]
    pub fn can(&self, it: &Move) -> bool {
        let has = match it.by {
            By::Any => true,
            By::Fists => self.hands >= 2 && !self.throws,
            By::Foot => self.foot,
            By::Mouth => self.mouth,
            By::Hand => self.hands >= 2 && self.free && self.finds,
            By::Held if it.number == moves::THROW + 1 => self.throws && self.apart >= 2,
            By::Held => self.armed || self.throws,
        };
        // A lunge is for one out of reach, but for whoever has no other way.
        let near = self.apart <= it.reach;
        has && near
    }

    /// Which move it makes, by the draw `roll`; none, if there is none to make,
    /// or it is one it is not ready for: it does not weave the more for that.
    #[must_use]
    pub fn picks(&self, roll: u32) -> Option<Move> {
        let odds = |it: &Move| if self.hands >= 2 { it.odds } else { it.wild };
        let may: Vec<Move> = all().filter(|it| odds(it) > 0 && self.can(it)).collect();
        let sum = may.iter().map(odds).fold(0, u32::saturating_add);
        let mut left = roll.checked_rem(sum)?;
        may.into_iter()
            .find(|it| {
                let own = odds(it);
                let its = left < own;
                left = left.saturating_sub(own);
                its
            })
            .filter(|it| self.ready || !it.strikes)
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

/// Those who brawl now, of `fighters`: in a fight that goes on, and not with
/// something of the wild, which each goes about as its mind has it.
pub fn brawling(fighters: antwika_abi::kernel::ColumnRef<'_>) -> BTreeMap<u32, Fighter> {
    let all = fighters.slots.iter().copied();
    let all = all.zip(fighters.values.chunks(Fighter::WORDS).map(Fighter::read));
    all.filter(|(_, it)| it.ended == 0 && it.over != chronicle::ATTACKED)
        .collect()
}

/// What a hand that holds `held`, the first `free` one or not, does of what the
/// one it is of, `it`, does in a fight at `now`: takes up what that takes up, or lets go what it throws.
#[must_use]
pub fn grips(it: &Fighter, free: bool, held: Option<u32>, now: u32) -> Grip {
    let asks = |act: u32, into: Entity| Grip {
        act,
        item: it.what,
        into,
        count: 0,
    };
    // Asked a tick before, it is done as it lands.
    let due = it.lands == now.wrapping_add(1);
    match it.act.checked_sub(1).filter(|_| due) {
        Some(moves::GRAB) if free => Grip {
            count: 1,
            ..asks(TAKE, Entity::NONE)
        },
        Some(moves::THROW) if held == Some(it.what.slot) => asks(THROW, it.foe),
        _ => Grip::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROWN: Body = Body {
        hands: 2,
        free: true,
        foot: true,
        mouth: true,
        armed: false,
        throws: false,
        finds: false,
        apart: 1,
        ready: true,
    };

    /// The moves `body` makes over many draws, by their numbers.
    fn made(body: Body) -> BTreeSet<u32> {
        let rolls = 0..500_u32;
        rolls
            .filter_map(|roll| body.picks(roll))
            .map(|it| it.number.saturating_sub(1))
            .collect()
    }

    #[test]
    fn a_body_fights_with_what_it_has_and_what_is_in_reach() {
        use moves::*;
        let set = |of: &[u32]| of.iter().copied().collect::<BTreeSet<u32>>();
        assert_eq!(made(GROWN), set(&[PUNCH, KICK, LUNGE, BITE, WEAVE]));
        // Two tiles off, it lunges, and weaves.
        let off = Body { apart: 2, ..GROWN };
        assert_eq!(made(off), set(&[LUNGE, WEAVE]));
        // Having struck, it waits; it may take something up meanwhile.
        let spent = Body {
            ready: false,
            finds: true,
            ..GROWN
        };
        assert_eq!(made(spent), set(&[GRAB, WEAVE]));
        // A stone in its hand it hits with, or, farther off, throws.
        let stone = Body {
            free: false,
            throws: true,
            ..GROWN
        };
        assert_eq!(made(stone), set(&[KICK, LUNGE, BITE, SWING, WEAVE]));
        let far = Body { apart: 4, ..stone };
        assert_eq!(made(far), set(&[THROW]));
        // What has no hands bites, and strikes with its feet; what has nothing,
        // or nobody near, does nothing.
        let wild = Body { hands: 0, ..GROWN };
        assert_eq!(made(wild), set(&[KICK, LUNGE, BITE, WEAVE]));
        assert_eq!(made(Body { apart: 9, ..GROWN }), set(&[]));
    }

    #[test]
    fn every_move_has_its_number_and_only_reeling_is_never_chosen() {
        assert_eq!(numbered(0), None);
        let never: Vec<u32> = all()
            .filter(|it| it.odds == 0 && it.wild == 0)
            .map(|it| it.number)
            .collect();
        assert_eq!(never, [moves::REEL + 1]);
        assert_eq!(numbered(moves::BITE + 1).unwrap().by, By::Mouth);
        assert!(all().all(|it| it.lands + it.after > 0));
    }

    #[test]
    fn a_hand_in_a_fight_takes_up_and_throws_and_nothing_else() {
        let (stone, foe) = (Entity::new(7, 0), Entity::new(2, 0));
        let at = |act: u32| Fighter {
            act: act + 1,
            what: stone,
            foe,
            lands: 10,
            ..Fighter::default()
        };
        let act = |act, held: Option<u32>, now| {
            let free = held.is_none();
            grips(&at(act), free, held, now).act
        };
        assert_eq!(act(moves::GRAB, None, 9), TAKE);
        assert_eq!(act(moves::GRAB, None, 8), 0, "not yet");
        assert_eq!(act(moves::GRAB, Some(3), 9), 0, "its other hand");
        assert_eq!(grips(&at(moves::THROW), false, Some(7), 9).into, foe);
        assert_eq!(act(moves::THROW, Some(7), 9), THROW);
        assert_eq!(act(moves::THROW, None, 9), 0);
        assert_eq!(act(moves::PUNCH, None, 9), 0);
        assert_eq!(grips(&Fighter::default(), true, None, 0).act, 0);
    }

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

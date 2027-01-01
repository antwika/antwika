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
        maimed: crate::Maimed,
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
        temper: crate::Temper,
        chunk: crate::Chunk,
        solid: crate::Solid,
        size: crate::Size,
        air: crate::Air,
    }
}

antwika_abi::writes! {
    /// The components `melee` writes, and spawns.
    pub struct MeleeWrites {
        fighter: crate::Fighter,
        witness: crate::Witness,
        knock: crate::Knock,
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
    /// Whether it may step about the other: it brawls, and stands on both feet.
    pub steps: bool,
}

impl Body {
    /// Whether it can make the move `it` where it stands, once it is ready to.
    #[must_use]
    pub fn can(&self, it: &Move) -> bool {
        let has = match it.by {
            By::Any => self.steps || it.number != moves::CIRCLE + 1,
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

/// What one by a brawl does about it (D-600).
pub const WATCHES: u32 = 1;
pub const LEAVES: u32 = 2;
pub const CHEERS: u32 = 3;

/// One by a brawl it is not in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bystander {
    /// A child, or a creature, or hurt itself.
    pub frail: bool,
    pub bold: bool,
    /// One of those at it is dearer to it than the others.
    pub dear: bool,
    /// One of those at it is one it cannot stand.
    pub hates: bool,
}

impl Bystander {
    /// What it does, by the draw `roll`: of a hundred `leave`, and a fourth as many
    /// of the bold, none to whom one of them is dear; the frail always.
    #[must_use]
    pub fn does(self, roll: u32, leave: u32) -> u32 {
        let leave = match (self.dear, self.bold) {
            (true, _) => 0,
            (_, true) => leave / 4,
            _ => leave,
        };
        match (self.frail || roll % 100 < leave, self.hates) {
            (true, _) => LEAVES,
            (_, true) => CHEERS,
            _ => WATCHES,
        }
    }
}

/// Those by a brawl, of the column of `witnesses`, and the one of it each minds.
pub fn bystanders(witnesses: antwika_abi::kernel::ColumnRef<'_>) -> BTreeMap<u32, Witness> {
    let all = witnesses.slots.iter().copied();
    all.zip(witnesses.values.chunks(Witness::WORDS).map(Witness::read))
        .collect()
}

/// The step from `here` of those `open` that leads farthest from all of `from`, or,
/// `nearer`, that leads nearest to one of them but not beside it; none, if none is
/// better than to stay.
#[must_use]
pub fn step(
    here: (i32, i32),
    from: &[(i32, i32)],
    nearer: bool,
    open: &dyn Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let far = |at: (i32, i32)| -> i64 {
        let of = |it: &(i32, i32)| {
            let (x, y) = (
                i64::from(at.0.abs_diff(it.0)),
                i64::from(at.1.abs_diff(it.1)),
            );
            x.saturating_mul(x).saturating_add(y.saturating_mul(y))
        };
        from.iter().map(of).min().unwrap_or(0)
    };
    let to = |by: (i32, i32)| (here.0.saturating_add(by.0), here.1.saturating_add(by.1));
    let ways = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
    let ways = ways.filter(|&by| by != (0, 0) && open(to(by)));
    // Not past a corner.
    let ways = ways.filter(|&(x, y)| x == 0 || y == 0 || open(to((x, 0))) && open(to((0, y))));
    if nearer {
        let ways = ways.filter(|&by| far(to(by)) > 3 && far(to(by)) < far(here));
        return ways.min_by_key(|&by| (far(to(by)), by));
    }
    ways.filter(|&by| far(to(by)) > far(here))
        .max_by_key(|&by| (far(to(by)), by))
}

/// The step one in a fight takes from `here` about the one it is at, at `foe`, by the
/// draw `roll` (D-601): round it, beside it still, or, one time in four, or if it
/// cannot, back from it; off it at once, if both are on one tile.
#[must_use]
pub fn round(
    here: (i32, i32),
    foe: (i32, i32),
    roll: u32,
    open: &dyn Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let far = |at: (i32, i32)| at.0.abs_diff(foe.0).max(at.1.abs_diff(foe.1));
    let to = |by: (i32, i32)| (here.0.saturating_add(by.0), here.1.saturating_add(by.1));
    let ways = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
    let ways = ways.filter(|&by| by != (0, 0) && open(to(by)));
    let ways = ways.filter(|&(x, y)| x == 0 || y == 0 || open(to((x, 0))) && open(to((0, y))));
    let (beside, back): (Vec<_>, Vec<_>) = ways
        .filter(|&by| (1..=2).contains(&far(to(by))))
        .partition(|&by| far(to(by)) == 1);
    let of = if back.is_empty() || !beside.is_empty() && !roll.is_multiple_of(4) {
        beside
    } else {
        back
    };
    let which = usize::try_from(roll >> 8).ok()?.checked_rem(of.len())?;
    of.get(which).copied()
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
        steps: true,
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
    fn one_by_a_brawl_watches_cheers_or_leaves() {
        let by = Bystander::default();
        let of = |it: Bystander| [0, 34, 35, 99].map(|roll| it.does(roll, 35));
        assert_eq!(of(by), [LEAVES, LEAVES, WATCHES, WATCHES]);
        let bold = Bystander { bold: true, ..by };
        assert_eq!(of(bold), [LEAVES, WATCHES, WATCHES, WATCHES]);
        let dear = Bystander { dear: true, ..by };
        assert_eq!(of(dear), [WATCHES; 4]);
        let hates = Bystander {
            hates: true,
            ..bold
        };
        assert_eq!(of(hates), [LEAVES, CHEERS, CHEERS, CHEERS]);
        let frail = Bystander {
            frail: true,
            ..hates
        };
        assert_eq!(of(frail), [LEAVES; 4]);
    }

    #[test]
    fn it_steps_away_from_all_of_them_or_up_to_see_and_past_no_corner() {
        let open = |_: (i32, i32)| true;
        let two = [(5, 5), (6, 5)];
        assert_eq!(step((7, 5), &two, false, &open).map(|by| by.0), Some(1));
        // Nearer, but not beside them.
        assert_eq!(step((10, 5), &two, true, &open), Some((-1, 0)));
        assert_eq!(step((8, 5), &two, true, &open), None);
        // In a corner it stays; and a way between two corners is none.
        assert_eq!(step((7, 5), &two, false, &|_| false), None);
        let slit = |at: (i32, i32)| at == (8, 6);
        assert_eq!(step((7, 5), &two, false, &slit), None);
    }

    #[test]
    fn it_goes_round_the_one_it_is_at_or_back_from_it() {
        let rolls = || (0..64_u32).map(|n| n.wrapping_mul(0x9e37_79b9));
        let far = |by: (i32, i32)| {
            let at = (4_i32.saturating_add(by.0), 5_i32.saturating_add(by.1));
            at.0.abs_diff(5).max(at.1.abs_diff(5))
        };
        let open = |_: (i32, i32)| true;
        let went: BTreeSet<u32> = rolls()
            .filter_map(|roll| round((4, 5), (5, 5), roll, &open).map(far))
            .collect();
        assert_eq!(went, BTreeSet::from([1, 2]));
        // On one tile, off it; with nowhere to go, nowhere.
        let off = |by: (i32, i32)| by != (0, 0);
        assert!(rolls().all(|roll| round((5, 5), (5, 5), roll, &open).is_some_and(off)));
        assert_eq!(round((4, 5), (5, 5), 9, &|_| false), None);
    }

    #[test]
    fn a_body_fights_with_what_it_has_and_what_is_in_reach() {
        use moves::*;
        let set = |of: &[u32]| of.iter().copied().collect::<BTreeSet<u32>>();
        let feet = [WEAVE, CIRCLE];
        let set = |of: &[u32]| set(&[of, &feet].concat());
        assert_eq!(made(GROWN), set(&[PUNCH, KICK, LUNGE, BITE, SLAM]));
        // Two tiles off, it lunges, and weaves.
        let off = Body { apart: 2, ..GROWN };
        assert_eq!(made(off), set(&[LUNGE]));
        // Having struck, it waits; it may take something up meanwhile.
        let spent = Body {
            ready: false,
            finds: true,
            ..GROWN
        };
        assert_eq!(made(spent), set(&[GRAB]));
        // A stone in its hand it hits with, or, farther off, throws.
        let stone = Body {
            free: false,
            throws: true,
            ..GROWN
        };
        assert_eq!(made(stone), set(&[KICK, LUNGE, BITE, SWING]));
        let far = Body { apart: 4, ..stone };
        assert_eq!(made(far), BTreeSet::from([THROW]));
        // What has no hands bites, and strikes with its feet; what has nothing,
        // or nobody near, does nothing.
        let wild = Body { hands: 0, ..GROWN };
        assert_eq!(made(wild), set(&[KICK, LUNGE, BITE]));
        assert_eq!(made(Body { apart: 9, ..GROWN }), BTreeSet::new());
    }

    #[test]
    fn every_move_has_its_number_and_only_reeling_is_never_chosen() {
        assert_eq!(numbered(0), None);
        let never: Vec<u32> = all()
            .filter(|it| it.odds == 0 && it.wild == 0)
            .map(|it| it.number)
            .collect();
        assert_eq!(never, [moves::REEL + 1, moves::FLOORED + 1]);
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

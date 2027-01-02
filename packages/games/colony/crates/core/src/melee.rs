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
        mood: crate::Mood,
        worth: crate::Worth,
        heard: crate::Heard,
        door: crate::Door,
        bed: crate::Bed,
        wall: crate::Wall,
        torch: crate::Torch,
        coffer: crate::Coffer,
        basin: crate::Basin,
        pump: crate::Pump,
        pipe: crate::Pipe,
        valve: crate::Valve,
        workshop: crate::Workshop,
        fitted: crate::Fitted,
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
        shaken: crate::Shaken,
        reckoning: crate::Reckoning,
        plot: crate::Plot,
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
    pub floors: u32,
    pub strikes: bool,
    /// How much one must mean it to do it, and the most (D-655).
    pub least: u32,
    pub most: u32,
}

/// All of them.
pub fn all() -> impl Iterator<Item = Move> {
    (1_u32..).zip(moves::ALL).map(|(number, row)| {
        let [
            by,
            reach,
            lands,
            after,
            power,
            odds,
            wild,
            push,
            floors,
            strikes,
            least,
            most,
        ] = *row;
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
            floors,
            strikes: strikes != 0,
            least,
            most,
        }
    })
}

/// The move numbered `number`, one more than its place in the list.
pub fn numbered(number: u32) -> Option<Move> {
    all().find(|it| it.number == number)
}

/// What one in a fight means to do to the other (D-655).
pub const TEASE: u32 = 1;
pub const HURT: u32 = 2;
pub const KILL: u32 = 3;

/// What one in a fight is at in it, its `way`: it brawls; it punishes a thief; it
/// takes its punishment; it has given in; it runs (D-655, D-657).
pub const BRAWLS: u32 = 0;
pub const PUNISHES: u32 = 1;
pub const TAKES: u32 = 2;
pub const YIELDS: u32 = 3;
pub const RUNS: u32 = 4;

/// How hard one strikes that means so much, in hundredths, and for how long it goes
/// on, in hundredths of what a fight lasts.
#[must_use]
pub fn measure(intent: u32) -> (u32, u32) {
    match intent {
        TEASE => (35, 70),
        KILL => (125, 240),
        _ => (70, 150),
    }
}

/// The least warmth, ill as it is, at which one may mean to kill.
const DEADLY: i32 = -400;

/// How much one means it (D-655), by what the fight is over, `what`, how it feels for
/// the other, its `mood`, and the draw `roll`; `rash` if it is one to be carried away.
#[must_use]
pub fn intends(what: u32, warmth: i32, mood: i32, rash: bool, roll: u32) -> u32 {
    let over = match what {
        chronicle::STOLE => 300,
        // For its life (D-693).
        chronicle::AMBUSHED => 600,
        chronicle::SHOVED => 220,
        _ => 150,
    };
    let ill = warmth.min(0).unsigned_abs() / 2;
    let low = mood.min(0).unsigned_abs() / 4;
    let heat = [ill, low, u32::from(rash).saturating_mul(80), roll % 300];
    match heat.into_iter().fold(over, u32::saturating_add) {
        0..=419 => TEASE,
        920.. if warmth <= DEADLY => KILL,
        _ => HURT,
    }
}

/// What one that means it less does as it takes in how the other means it, by the draw
/// `roll`: of a hundred of the `bold` ninety come to mean it as much, and of others
/// fifty-five; the rest give in, or run, from one that would kill more often.
#[must_use]
pub fn answers(theirs: u32, bold: bool, roll: u32) -> u32 {
    let rises = if bold { 90 } else { 55 };
    let runs = if theirs >= KILL { 75 } else { 35 };
    match (roll % 100 < rises, (roll >> 8) % 100 < runs) {
        (true, _) => BRAWLS,
        (_, true) => RUNS,
        _ => YIELDS,
    }
}

/// How low the worst hurt part of one may be, in hundredths of whole, before it has had
/// enough: the sooner the less it means it; one that would kill never has.
#[must_use]
pub fn bears(intent: u32, bold: bool) -> u32 {
    match (intent, bold) {
        (TEASE, _) => 90,
        (KILL, _) => 0,
        (_, true) => 45,
        _ => 62,
    }
}

/// How one punishes whoever took a thing worth `share` thousandths of all it has to
/// it, by the draw `roll` (D-657): how hard it means it, and how many blows.
#[must_use]
pub fn punishes(share: u32, roll: u32) -> (u32, u32) {
    match share {
        0..=39 => (TEASE, 1),
        40..=149 => (HURT, 2),
        150..=399 => (HURT, 3_u32.saturating_add(roll % 2)),
        _ => (HURT, 5_u32.saturating_add(roll % 2)),
    }
}

/// How shaken one is, out of a thousand, by a fight in which so much was meant (D-658),
/// in which it took so much harm, and that it lost or not.
#[must_use]
pub fn shock(intent: u32, taken: u32, lost: bool) -> u32 {
    let of: u32 = match intent {
        TEASE => 60,
        KILL => 500,
        _ => 260,
    };
    let taken = taken.saturating_mul(3).min(350);
    let lost = if lost { of / 2 } else { 0 };
    of.saturating_add(taken).saturating_add(lost).min(1000)
}

/// How much one more shock of `more` shakes one that is `depth` shaken already.
#[must_use]
pub fn deepens(depth: u32, more: u32) -> u32 {
    depth
        .max(more)
        .saturating_add(depth.min(more) / 2)
        .min(1000)
}

/// How near the place of a fight is too near to one it shook, in tiles.
pub const AVOIDS: u32 = 10;
/// How shaken one must be to let its work be for a time.
pub const MOPES: u32 = 200;
/// For how many ticks it does, or does not, at a time.
const SPELL: u32 = 450;

impl Shaken {
    /// Whether it is fit for no work at `now`, as it broods on it (D-658): for a good
    /// while after, and then for spells, the more of them the more it is shaken still.
    #[must_use]
    pub fn broods(&self, slot: u32, now: u32) -> bool {
        let first = now.wrapping_sub(self.since) < self.most.saturating_mul(2);
        let spell = now.wrapping_add(slot.wrapping_mul(97)) / SPELL;
        let roll = spell.wrapping_mul(0x9e37_79b9).wrapping_add(slot) >> 7;
        let odds = self.depth.saturating_sub(MOPES);
        self.depth >= MOPES && (first || roll % 1000 < odds)
    }

    /// How much less a thing to do at `at` weighs for it (D-660): near the place, and
    /// near whom it fought, who is at `foe`.
    #[must_use]
    pub fn shuns(&self, at: Spot, foe: Option<Spot>) -> i32 {
        let near = |of: Spot, within: u32| {
            of.2 == at.2 && of.0.abs_diff(at.0).max(of.1.abs_diff(at.1)) <= within
        };
        let place = near((self.x, self.y, self.z), AVOIDS);
        let foe = foe.is_some_and(|foe| near(foe, AVOIDS / 2));
        let times = u32::from(place).saturating_add(u32::from(foe));
        i32::try_from(self.depth.saturating_mul(times)).unwrap_or(0)
    }
}

/// The choices of one shaken by a fight, or with a friend that is, as they weigh with
/// that on its mind (D-658, D-660): `own`, how it is shaken itself, with where whom it
/// fought is; `friend`, how shaken each is it is fond of; `fond`, whether it is so of
/// one. A need as before, and what is urgent.
pub fn weighs(
    choices: &mut [Choice],
    own: Option<(&Shaken, Option<Spot>)>,
    friend: &dyn Fn(u32) -> u32,
    fond: &dyn Fn(u32) -> bool,
) {
    for it in choices {
        let needs = matches!(it.task, DRINK | EAT | SLEEP | ROUGH);
        if needs || words::tasks::URGENT.contains(&it.task) {
            continue;
        }
        let much = |depth: u32, parts: u32| {
            let part = depth.checked_div(parts).unwrap_or(0);
            i32::try_from(part).unwrap_or(0)
        };
        let mut by = 0_i32;
        if let Some((shaken, foe)) = own {
            let at = it.at.map(|(x, y)| (x, y, it.level));
            by = by.saturating_sub(at.map_or(0, |at| shaken.shuns(at, foe) / 2));
            if it.task == CHAT {
                // A friend to talk to is what it wants, and anybody but that one.
                by = by.saturating_add(match (it.aid == shaken.foe.slot, fond(it.aid)) {
                    (true, _) => much(shaken.depth, 1).saturating_mul(-2),
                    (_, true) => much(shaken.depth, 2),
                    _ => 0,
                });
            }
        }
        if it.task == CHAT && fond(it.aid) {
            by = by.saturating_add(much(friend(it.aid), 3));
        }
        it.score = it.score.saturating_add(by);
    }
}

/// Where one goes from `here` to be well away from where it fought, `from`, and from
/// whom, at `foe` (D-660): the nearest of the places `open` to it far enough off, those
/// the other way from that one first.
#[must_use]
pub fn refuge(
    here: Spot,
    from: Spot,
    foe: Option<Spot>,
    open: &dyn Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let far = |a: (i32, i32), b: Spot| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
    let wide = i32::try_from(AVOIDS).unwrap_or(0).saturating_add(3);
    let ways = (wide.saturating_neg()..=wide)
        .flat_map(|x| (wide.saturating_neg()..=wide).map(move |y| (x, y)));
    let ways = ways.map(|(x, y)| (from.0.saturating_add(x), from.1.saturating_add(y)));
    let ways = ways.filter(|&at| far(at, from) > AVOIDS && open(at));
    let foe = foe.filter(|foe| foe.2 == here.2);
    ways.min_by_key(|&at| {
        let near = foe.map_or(0, |foe| {
            AVOIDS.saturating_mul(2).saturating_sub(far(at, foe))
        });
        (far(at, here).saturating_add(near), at)
    })
}

/// Those shaken, of the column `shaken`.
pub fn shaken(shaken: antwika_abi::kernel::ColumnRef<'_>) -> BTreeMap<u32, Shaken> {
    let all = shaken.slots.iter().copied();
    all.zip(shaken.values.chunks(Shaken::WORDS).map(Shaken::read))
        .collect()
}

/// The thief each that knows of its theft is after at `now`, of the column
/// `reckonings` (D-657).
pub fn after(reckonings: antwika_abi::kernel::ColumnRef<'_>, now: u32) -> BTreeMap<u32, Reckoning> {
    let all = reckonings.slots.iter().copied();
    let all = all.zip(
        reckonings
            .values
            .chunks(Reckoning::WORDS)
            .map(Reckoning::read),
    );
    all.filter(|(_, it)| (it.knows..it.until).contains(&now))
        .collect()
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
    /// How much it means it (D-655).
    pub intent: u32,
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
        has && near && (it.least..=it.most).contains(&self.intent)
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
        // The one shoved is at the other. A theft is for `Reckoning` (D-657).
        chronicle::SHOVED => (note.who, note.other),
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
        intent: HURT,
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
        assert_eq!(
            made(GROWN),
            set(&[
                PUNCH, KICK, LUNGE, BITE, SLAM, HEADBUTT, PULL, TACKLE, SUPLEX
            ])
        );
        // Two tiles off, it lunges, and weaves.
        let off = Body { apart: 2, ..GROWN };
        assert_eq!(made(off), set(&[LUNGE, TACKLE]));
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
        assert_eq!(
            made(stone),
            set(&[KICK, LUNGE, BITE, SWING, HEADBUTT, TACKLE, SPIN])
        );
        let far = Body { apart: 4, ..stone };
        assert_eq!(made(far), BTreeSet::from([THROW]));
        // To tease it does nothing that hurts much, and to kill no child's tricks.
        let teases = Body {
            intent: TEASE,
            ..GROWN
        };
        assert_eq!(made(teases), set(&[PUNCH, KICK, LUNGE, SLAM, PULL]));
        let kills = Body {
            intent: KILL,
            ..GROWN
        };
        assert!(!made(kills).contains(&PULL));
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
    fn one_means_it_the_more_the_worse_it_feels() {
        // D-655: two who quarrel, neither ill at ease: a tease, now and then more.
        let of = |what, warmth, mood| {
            let all = (0..300).map(|roll| intends(what, warmth, mood, false, roll));
            all.collect::<BTreeSet<u32>>()
        };
        assert_eq!(of(chronicle::ARGUED, 0, 0), BTreeSet::from([TEASE, HURT]));
        assert_eq!(of(chronicle::SHOVED, -500, -400), BTreeSet::from([HURT]));
        assert!(of(chronicle::ARGUED, -900, -900).contains(&KILL));
        // Nobody would kill one it does not hate.
        assert!(!of(chronicle::STOLE, 0, -1000).contains(&KILL));
        assert_eq!(intends(chronicle::SHOVED, -100, 0, true, 100), HURT);
        // The more it means it, the harder and the longer.
        let all = [TEASE, HURT, KILL].map(measure);
        assert!(all[0] < all[1] && all[1] < all[2] && all[0].1 < all[1].1);
    }

    #[test]
    fn one_that_means_it_less_rises_to_it_gives_in_or_runs() {
        let of = |theirs, bold| {
            let rolls = (0..4000_u32).map(|it| it.wrapping_mul(7919));
            let all = rolls.map(|roll| answers(theirs, bold, roll));
            all.fold([0_u32; 5], |mut all, way| {
                all[usize::try_from(way).unwrap()] += 1;
                all
            })
        };
        let (shy, bold) = (of(KILL, false), of(HURT, true));
        assert!(
            shy.iter()
                .enumerate()
                .all(|(way, &many)| (many > 0) == [0, 3, 4].contains(&way))
        );
        assert!(bold[0] > shy[0] && shy[4] > shy[3], "{shy:?} {bold:?}");
        assert!(bears(TEASE, true) > bears(HURT, false));
        assert!(bears(HURT, false) > bears(HURT, true) && bears(KILL, false) == 0);
    }

    #[test]
    fn a_thief_is_punished_by_what_the_thing_was_to_its_owner() {
        let of = |share| punishes(share, 1);
        assert_eq!(of(10), (TEASE, 1));
        assert_eq!(
            [of(60), of(200), of(900)],
            [(HURT, 2), (HURT, 4), (HURT, 6)]
        );
    }

    #[test]
    fn a_fight_shakes_the_loser_the_most_and_it_broods_and_keeps_away() {
        assert!(shock(TEASE, 0, false) < shock(HURT, 0, false));
        assert!(shock(HURT, 40, false) < shock(HURT, 40, true));
        assert_eq!(shock(KILL, 900, true), 1000);
        assert_eq!((deepens(400, 200), deepens(900, 800)), (500, 1000));
        let it = Shaken {
            depth: 700,
            most: 800,
            x: 5,
            y: 5,
            z: 1,
            since: 100,
            ..Shaken::default()
        };
        // At first always, and then for a part of the time.
        assert!(it.broods(3, 200));
        let later = (0..200)
            .filter(|it| *it > 0)
            .map(|spell| 2000 + spell * SPELL);
        let broods = later.filter(|&now| it.broods(3, now)).count();
        assert!((60..140).contains(&broods), "{broods}");
        let over = Shaken { depth: 90, ..it };
        assert!(!over.broods(3, 200));
        let foe = Some((30, 5, 1));
        assert_eq!(it.shuns((9, 9, 1), foe), 700);
        assert_eq!(it.shuns((28, 5, 1), foe), 700);
        assert_eq!(it.shuns((9, 9, 2), foe), 0);
        assert_eq!(it.shuns((9, 9, 1), Some((9, 9, 1))), 1400);
    }

    #[test]
    fn what_a_fight_did_weighs_in_what_one_does_next() {
        let of = |task, at, aid| Choice {
            task,
            at,
            level: 1,
            aid,
            score: 1000,
            ..Choice::WORK
        };
        let (near, far) = (Some((6, 5)), Some((40, 5)));
        let given = [
            of(CRAFT, near, 9),
            of(CRAFT, far, 9),
            of(EAT, near, 9),
            of(CHAT, far, 2),
            of(CHAT, far, 3),
            of(CHAT, far, 4),
            of(HEAL, near, 9),
        ];
        let shaken = Shaken {
            depth: 600,
            foe: Entity::new(2, 0),
            x: 5,
            y: 5,
            z: 1,
            ..Shaken::default()
        };
        let scores = |own, friend: u32| {
            let mut all = given;
            weighs(
                &mut all,
                own,
                &|it| if it == 3 { friend } else { 0 },
                &|it| it == 3,
            );
            all.map(|it| it.score)
        };
        let own = scores(Some((&shaken, Some((60, 5, 1)))), 0);
        assert_eq!(own, [700, 1000, 1000, -200, 1300, 1000, 1000]);
        // And whoever has a friend that is shaken goes to talk with it.
        let friend = scores(None, 600);
        assert_eq!(friend, [1000, 1000, 1000, 1000, 1200, 1000, 1000]);
    }

    #[test]
    fn it_goes_well_away_the_other_way_from_whom_it_fought() {
        let (here, from) = ((20, 20, 1), (21, 20, 1));
        let to = refuge(here, from, Some((22, 20, 1)), &|_| true).unwrap();
        assert!(to.0 <= 10, "{to:?}");
        // By one way out alone it goes that way; with none, nowhere.
        let east = refuge(here, from, None, &|at| at == (33, 20));
        assert_eq!(east, Some((33, 20)));
        assert_eq!(refuge(here, from, None, &|_| false), None);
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
    fn a_quarrel_and_a_shove_come_to_blows_and_nothing_else() {
        let dwarf = |slot| Entity::new(slot, 0);
        let of = |what, other| begins(&chronicle::note(dwarf(1), what, other, 5, 0));
        assert_eq!(of(chronicle::ARGUED, dwarf(2)), Some((dwarf(1), dwarf(2))));
        assert_eq!(of(chronicle::SHOVED, dwarf(2)), Some((dwarf(1), dwarf(2))));
        assert_eq!(of(chronicle::STOLE, dwarf(2)), None, "that is punished");
        assert_eq!(of(chronicle::BORN, dwarf(2)), None);
        assert_eq!(of(chronicle::ARGUED, Entity::NONE), None);
    }
}

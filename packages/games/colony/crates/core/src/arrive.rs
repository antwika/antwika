//! Newcomers (D-145): migrants drawn to a colony that does well, and
//! children born to a female and a male dwarf fond of each other.
//!
//! A dwarf is many things linked together, its body's parts and what it
//! carries, and a system cannot know the entity of a thing it spawns
//! until the tick after; so a newcomer is made a layer a tick, by its
//! body's plan, its world's Anatomy (D-157): its body first, on the
//! tick after its chest, its face and its pack, then what hangs on those, and so on, each piece
//! noting its place in the plan, so that the next is put on it. Energy and
//! water are never made (D-79): its body starts with none, and draws both
//! from the earth until it has its fill, as growing things do; it comes
//! with an empty waterskin and no purse, its things its own, and an
//! account with the treasury (D-164, D-174).
//!
//! Now and then a migrant comes, the likelier the better word of the
//! colony goes (D-153): of its mood, whether its dwarves are fed and
//! watered, have beds and food in store, and how many have died; of the
//! trade the colony most wants and lacks. And while the colony has a bed
//! for each, a good meal for each besides what they carry, is half fed
//! and watered on the whole, none spent, and is content, a female and a
//! male dwarf (D-469) fond of each other, both content, with no child yet growing up, have one,
//! which grows up at play and starts work once grown.

use super::*;

/// What weighs in how the colony stands (D-153), as `arrive`'s settings
/// say (D-390): its dwarves' mood on average, by a `mood_share`th; more
/// or less by `fed` for whether they are fed and watered, by `bedded` for
/// beds for all and by `stocked` for food in store; less `loss` for each
/// dead since the last look. Word of it carries a `carries`th of the way
/// from what was said before.
#[derive(Clone, Copy)]
pub struct Standing {
    pub mood_share: i32,
    pub fed: i32,
    pub bedded: i32,
    pub stocked: i32,
    pub loss: i32,
    pub carries: i32,
}

impl Standing {
    /// The weights `setting` gives, each by its key; `UNTUNED` if one is
    /// missing.
    pub fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            mood_share: get("standing_mood_share")?,
            fed: get("standing_fed")?,
            bedded: get("standing_bedded")?,
            stocked: get("standing_stocked")?,
            loss: get("standing_loss")?,
            carries: get("word_carries")?,
        })
    }
}

/// How the colony stands, from -1000 to 1000 (D-153), by `weights`: its
/// dwarves' mood on average, whether they are `fed` and watered, have
/// `beds` for all and food `stored`, and how many `died` since the last
/// look.
pub fn standing(
    mood: i32,
    (fed, beds, stored): (bool, bool, bool),
    died: u32,
    weights: Standing,
) -> i32 {
    let either = |good: bool, by: i32| if good { by } else { by.saturating_neg() };
    let losses = i32::try_from(died)
        .unwrap_or(i32::MAX)
        .saturating_mul(weights.loss);
    mood.clamp(-1000, 1000)
        .checked_div(weights.mood_share)
        .unwrap_or(0)
        .saturating_add(either(fed, weights.fed))
        .saturating_add(either(beds, weights.bedded))
        .saturating_add(either(stored, weights.stocked))
        .saturating_sub(losses)
        .clamp(-1000, 1000)
}

/// What is said of the colony after a look at how it `stands` (D-153):
/// at the first, just that; after, word carries a `carries`th of the way
/// from what was said before.
pub fn heard(said: Renown, stands: i32, carries: i32) -> i32 {
    if said.looks == 0 {
        return stands;
    }
    let toward = stands
        .saturating_sub(said.renown)
        .checked_div(carries)
        .unwrap_or(0);
    said.renown.saturating_add(toward)
}

/// Whether a migrant comes, with `renown`, of `draw`, a number from 0 to
/// a thousand times `odds`: the likelier the better the colony is spoken
/// of, never if ill (D-153).
pub fn drawn(renown: i32, draw: u32, odds: u32) -> bool {
    let renown = u32::try_from(renown).unwrap_or(0);
    draw.checked_rem(odds.max(1).saturating_mul(1000))
        .is_some_and(|draw| draw < renown)
}

/// How many migrants come at once to a colony as well spoken of as
/// `renown` (D-424): one, and one more for each `group_renown` of it.
pub fn group(renown: i32, group_renown: i32) -> u32 {
    let more = renown.max(0).checked_div(group_renown.max(1)).unwrap_or(0);
    u32::try_from(more).unwrap_or(0).saturating_add(1)
}

/// How many draws a newcomer's nature takes at most, so that each of a
/// group draws its own (D-424). Not tuning: room enough for its traits.
pub const DRAWS: u32 = 100;

/// What a piece of a newcomer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// A part of its body: a limb of a kind lending its strength, if any,
    /// and what else it is.
    Part(Option<(u32, u32)>, Organ),
    /// Fat, keeping what its blood can spare.
    Fat,
    /// Its face, and the heart shown near a friend.
    Face,
    Fond,
    /// A thing of a kind, a container holding so much if any, and with
    /// water room if it holds water.
    Thing(u32, u32, u32, u32),
    /// What it knows of a thing of its own: the thing, and the hand it
    /// is held by, each by its place in the plan.
    Knows(usize, usize),
}

impl What {
    /// The thing it knows of, and the hand that is in; none for a piece
    /// that is no memory.
    pub fn knows(self) -> Option<(usize, usize)> {
        match self {
            Self::Knows(thing, by) => Some((thing, by)),
            _ => None,
        }
    }
}

/// What else a part of the body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Organ {
    Plain,
    Head,
    Heart,
    Stomach,
    Mouth,
    Eye,
    Ear,
    Hand,
    Foot,
}

/// A piece of a newcomer: on which piece before it, by its place in the
/// plan, the body itself first, and what it is.
pub type Planned = (usize, What);

/// How a thing is held in a hand.
pub const HELD: u32 = common_components::hold::HELD;

/// The layer of the plan's piece at `index`: one past the piece it is
/// on, the body being 0; the plan's first piece, unused, standing for
/// the body.
pub fn stage(plan: &[Planned], index: usize) -> u32 {
    if index == 0 {
        return 0;
    }
    let (on, _) = plan.get(index).copied().unwrap_or((0, What::Fat));
    stage(plan, on).saturating_add(1)
}

/// The plan of a creature's body and belongings, as its world's Anatomy
/// entities say (D-157), by their index: the first place the body
/// itself.
pub fn plan_of(anatomy: ColumnRef<'_>, species: u32) -> Vec<Planned> {
    let mut pieces: Vec<Anatomy> = entries(anatomy)
        .map(|(_, words)| Anatomy::read(words))
        .filter(|piece| piece.species == species)
        .collect();
    pieces.sort_by_key(|piece| piece.index);
    let at = |index: u32| usize::try_from(index).unwrap_or(usize::MAX);
    let organs = [
        Organ::Plain,
        Organ::Head,
        Organ::Heart,
        Organ::Stomach,
        Organ::Mouth,
        Organ::Eye,
        Organ::Ear,
        Organ::Hand,
        Organ::Foot,
    ];
    let body = (0, What::Face);
    std::iter::once(body)
        .chain(pieces.iter().map(|piece| {
            let what = match piece.what {
                1 => What::Fat,
                2 => What::Face,
                3 => What::Fond,
                4 => What::Thing(piece.kind, piece.room, piece.how, piece.water),
                5 => What::Knows(at(piece.thing), at(piece.by)),
                _ => What::Part(
                    (piece.limb != u32::MAX).then_some((piece.limb, piece.brawn)),
                    organs.get(at(piece.organ)).copied().unwrap_or(Organ::Plain),
                ),
            };
            (at(piece.on), what)
        }))
        .collect()
}

/// How fast a newcomer's body fills from the earth, a tick, and each of
/// its parts, as `arrive`'s settings say (D-390).
pub type Fills = (u32, u32);

/// What a creature's body holds, as the world's Physique says (D-158).
pub fn physique_of(physique: ColumnRef<'_>, species: u32) -> Physique {
    entries(physique)
        .map(|(_, words)| Physique::read(words))
        .find(|physique| physique.species == species)
        .unwrap_or_default()
}

/// The body of a creature of `breed` as it comes to live in the cavern
/// `home`, at `at` (D-538): empty and filling from the earth, as a newcomer.
pub fn beast(
    breed: &Breed,
    home: Entity,
    (x, y, z): Spot,
    physique: &Physique,
    (body_fill, _): Fills,
) -> Parts {
    let mind = Mind {
        aid: Entity::NONE,
        tool: Entity::NONE,
        ..Mind::default()
    };
    let thought = Thought {
        habit: u32::MAX,
        first: u32::MAX,
        second: u32::MAX,
        third: u32::MAX,
        ..Thought::default()
    };
    let is = Beast {
        home,
        harm: breed.harm,
        every: breed.every,
        sees: breed.sees,
        fierce: breed.fierce,
        charm: breed.charm,
        hides: breed.hides,
        died: 0,
    };
    let position = Position {
        z,
        ..Position::at(x, y)
    };
    vec![
        (ArriveWrites::dwarf, mind.to_words()),
        (ArriveWrites::thought, thought.to_words()),
        (ArriveWrites::beast, is.to_words()),
        (
            ArriveWrites::species,
            Species {
                number: breed.species,
            }
            .to_words(),
        ),
        (
            ArriveWrites::water,
            Water {
                amount: 0,
                most: physique.most_water,
            }
            .to_words(),
        ),
        (ArriveWrites::seep, Seep { rate: body_fill }.to_words()),
        (
            ArriveWrites::sweat,
            Sweat {
                amount: 1,
                every: physique.sweat,
            }
            .to_words(),
        ),
        (
            ArriveWrites::rest,
            Rest {
                amount: physique.rest,
                most: physique.most_rest,
                asleep: false,
            }
            .to_words(),
        ),
        (ArriveWrites::drink, Drink { from: Entity::NONE }.to_words()),
        (ArriveWrites::lie, Lie::default().to_words()),
        (
            ArriveWrites::temper,
            Temper {
                sloth: breed.sloth,
                ..Temper::default()
            }
            .to_words(),
        ),
        (ArriveWrites::mood, Mood::default().to_words()),
        (
            ArriveWrites::energy,
            Energy {
                amount: 0,
                most: physique.most_energy,
            }
            .to_words(),
        ),
        (ArriveWrites::grow, Grow { rate: body_fill }.to_words()),
        (ArriveWrites::exertion, Exertion::default().to_words()),
        (ArriveWrites::intent, Intent::default().to_words()),
        (ArriveWrites::shove, Shove::default().to_words()),
        (
            ArriveWrites::walker,
            Walker {
                x,
                y,
                z,
                period: breed.period,
                ..Walker::default()
            }
            .to_words(),
        ),
        (ArriveWrites::destination, Destination::default().to_words()),
        (ArriveWrites::position, position.to_words()),
        (
            ArriveWrites::arrival,
            Arrival {
                mother: Entity::NONE,
                father: Entity::NONE,
                stage: 0,
            }
            .to_words(),
        ),
        // Its root a piece too: filled, it stops drawing on the earth.
        (
            ArriveWrites::piece,
            Piece {
                index: 0,
                of: Entity::NONE,
            }
            .to_words(),
        ),
    ]
}

/// The energy and water a piece at `index` fills to from the earth,
/// the body's at 0, as its `body` holds (D-158).
pub fn fill(plan: &[Planned], body: &Physique, index: usize) -> (u32, u32) {
    match plan.get(index).map(|&(_, what)| what) {
        _ if index == 0 => (body.energy, body.water),
        Some(What::Part(_, Organ::Stomach)) => (0, body.part_water),
        Some(What::Part(..)) => (body.part_energy, body.part_water),
        Some(What::Fat) => (body.fat, 0),
        Some(What::Thing(.., water)) => (0, water),
        _ => (0, 0),
    }
}

antwika_abi::reads! {
    /// The components `arrive` reads.
    pub struct ArriveReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        mood: crate::Mood,
        regard: crate::Regard,
        barter: crate::Barter,
        recipe: crate::Recipe,
        role: crate::Role,
        calling: crate::Calling,
        name: crate::Name,
        bed: crate::Bed,
        workshop: crate::Workshop,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        piece: crate::Piece,
        energy: crate::Energy,
        water: crate::Water,
        pool: crate::Pool,
        anatomy: crate::Anatomy,
        physique: crate::Physique,
        species: crate::Species,
        sweat: crate::Sweat,
        natures: crate::Natures,
        nature: crate::Nature,
        sex: crate::Sex,
        temper: crate::Temper,
        pastime: crate::Pastime,
        age: crate::Age,
        kin: crate::Kin,
        cavern: crate::Cavern,
        breed: crate::Breed,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        size: crate::Size,
        tile: crate::Tile,
        founder: crate::Founder,
        rest: crate::Rest,
        beast: crate::Beast,
        looks: crate::Looks,
    }
}

antwika_abi::writes! {
    /// The components `arrive` writes, and those it spawns with.
    pub struct ArriveWrites {
        arrival: crate::Arrival,
        youth: crate::Youth,
        renown: crate::Renown,
        grow: crate::Grow,
        seep: crate::Seep,
    }
    spawns {
        dwarf: crate::Mind,
        thought: crate::Thought,
        water: crate::Water,
        sweat: crate::Sweat,
        rest: crate::Rest,
        drink: crate::Drink,
        lie: crate::Lie,
        leisure: crate::Leisure,
        temper: crate::Temper,
        nature: crate::Nature,
        sex: crate::Sex,
        mood: crate::Mood,
        light: crate::Light,
        skill: crate::Skill,
        energy: crate::Energy,
        exertion: crate::Exertion,
        toil: crate::Toil,
        crafting: crate::Crafting,
        errand: crate::Errand,
        intent: crate::Intent,
        role: crate::Role,
        shove: crate::Shove,
        barter: crate::Barter,
        name: crate::Name,
        chatter: crate::Chatter,
        walker: crate::Walker,
        destination: crate::Destination,
        position: crate::Position,
        tile: crate::Tile,
        piece: crate::Piece,
        limb: crate::Limb,
        brawn: crate::Brawn,
        vital: crate::Vital,
        heart: crate::Heart,
        stomach: crate::Stomach,
        mouth: crate::Mouth,
        eye: crate::Eye,
        ear: crate::Ear,
        hand: crate::Hand,
        grip: crate::Grip,
        deed: crate::Deed,
        foot: crate::Foot,
        fat: crate::Fat,
        health: crate::Health,
        harm: crate::Harm,
        upkeep: crate::Upkeep,
        face: crate::Face,
        fond: crate::Fond,
        hide: crate::Hide,
        stack: crate::Stack,
        container: crate::Container,
        recall: crate::Recall,
        regard: crate::Regard,
        attached: crate::Attached,
        kin: crate::Kin,
        note: crate::Note,
        owner: crate::Owner,
        account: crate::Account,
        age: crate::Age,
        beast: crate::Beast,
        species: crate::Species,
        maimed: crate::Maimed,
        looks: crate::Looks,
    }
}

/// The components of a thing spawned, each by its column.
pub type Parts = Vec<(u32, Vec<u32>)>;

/// A newcomer's body: who it is, where, what it does best, its temper
/// and nature (D-162), and, born in the colony, its parents and when it
/// grows up.
#[derive(Clone, Copy, Debug)]
pub struct Newcomer {
    pub at: Spot,
    pub role: u32,
    pub name: u32,
    pub temper: Temper,
    pub nature: Option<Nature>,
    pub sex: Sex,
    pub parents: (Entity, Entity),
    pub grown: Option<u32>,
    /// How far the lamp it carries lights (D-427), and the fuel it holds,
    /// full (D-428).
    pub lamp: (u32, u32),
    /// How old it is, and how long it is to live (D-523).
    pub age: Age,
    /// What its years before it came have left it with (D-648): how practised it is,
    /// and the scars it bears.
    pub skill: Skill,
    pub scars: u32,
    /// How it looks (D-698).
    pub looks: Looks,
}

/// How practised one of `years` is at the `role` it comes for, by `roll` (D-648):
/// the more the older, and none before it was old enough to be taken on.
pub fn practised(role: u32, years: u32, roll: u32) -> Skill {
    /// Not tuning: the age one is taken on at, the jobs of a year, and by how many
    /// one has done more than another.
    const FROM: u32 = 16;
    const LUCK: u32 = 6;
    let mut words = Skill::default().to_words();
    let done = (years.saturating_sub(FROM) / 2).saturating_add(roll % LUCK);
    let at = usize::try_from(role).ok();
    let word = at.and_then(|at| words.get_mut(at));
    word.into_iter().for_each(|word| *word = done);
    Skill::read(&words)
}

/// The scars one of `years` bears (D-648), by `roll`: most none.
pub fn scars(years: u32, roll: u32) -> u32 {
    u32::from(roll % 100 < years)
}

/// A name for one of `sex` that none of `taken` has (D-649), of the first `names`, by
/// `roll`, the `nth` of those who come together another than those before it; once all
/// are, one past them.
pub fn name_of(sex: Sex, taken: &BTreeSet<u32>, names: u32, (roll, nth): (u32, u32)) -> u32 {
    let fits = |name: &u32| nature::name_from(*name, sex) == *name;
    let free: Vec<u32> = (0..names)
        .filter(|name| fits(name) && !taken.contains(name))
        .collect();
    // In an order of its own for each `roll`, not one after another in the list
    // (D-698).
    let mut free = free;
    free.sort_by_key(|&name| (crate::random_u32(u64::from(roll), 0, name, 54), name));
    let at = usize::try_from(nth).unwrap_or(0);
    let last = taken.last().map_or(0, |last| last.saturating_add(1));
    at.checked_rem(free.len())
        .and_then(|at| free.get(at).copied())
        .unwrap_or_else(|| nature::name_from(last, sex).saturating_add(nth.saturating_mul(2)))
}

/// What one of those who came together thinks of another (D-648), by the draw the two
/// have in common and its own: well, more or less, and of one in twelve ill.
pub fn first_regard(together: u32, own: u32) -> i32 {
    let signed =
        |roll: u32, most: u32| i32::try_from(roll.checked_rem(most).unwrap_or(0)).unwrap_or(0);
    let between = match together % 12 {
        0 => -90,
        _ => signed(together / 12, 200).saturating_add(70),
    };
    between.saturating_add(signed(own, 50)).saturating_sub(25)
}

/// Whether two are kin too near to have a child (D-523): parent and child,
/// or with a parent in common; `kin` each parent and child.
pub fn near_kin(kin: &[(u32, u32)], a: u32, b: u32) -> bool {
    let parents = |of: u32| -> BTreeSet<u32> {
        let its = kin.iter().filter(|&&(_, child)| child == of);
        its.map(|&(parent, _)| parent).collect()
    };
    let (of_a, of_b) = (parents(a), parents(b));
    of_a.contains(&b) || of_b.contains(&a) || !of_a.is_disjoint(&of_b)
}

/// Whom each might have a child with (D-528): one of the other sex, of no
/// near kin, neither with a child by another who lives. `kin` is each
/// parent and child, `grown` the sex of each grown one alive.
pub fn matches(kin: &[(u32, u32)], grown: &BTreeMap<u32, Sex>) -> BTreeMap<u32, BTreeSet<u32>> {
    let mut parents: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &(parent, child) in kin {
        parents.entry(child).or_default().insert(parent);
    }
    // Who each has a child by, of those who live.
    let mut mates: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for both in parents.values() {
        for &one in both {
            let others = both.iter().copied();
            let others = others.filter(|other| *other != one && grown.contains_key(other));
            mates.entry(one).or_default().extend(others);
        }
    }
    let none = BTreeSet::new();
    let of = |one: &u32| parents.get(one).unwrap_or(&none);
    let taken = |one: &u32, by: &u32| {
        let its = mates.get(one).unwrap_or(&none);
        !its.is_empty() && !its.contains(by)
    };
    let fits = |a: &u32, b: &u32| {
        nature::mother_first((grown.get(a).copied(), grown.get(b).copied())).is_some()
            && !of(a).contains(b)
            && !of(b).contains(a)
            && of(a).is_disjoint(of(b))
            && !taken(a, b)
            && !taken(b, a)
    };
    grown
        .keys()
        .map(|a| (*a, grown.keys().copied().filter(|b| fits(a, b)).collect()))
        .collect()
}

/// The components of a newcomer's body, as it comes, empty of energy and
/// water and filling from the earth, to hold what its `physique` says.
/// It fills `body_fill` a tick, of `(body_fill, part_fill)`.
pub fn body(newcomer: &Newcomer, physique: &Physique, (body_fill, _): Fills) -> Parts {
    let (x, y, z) = newcomer.at;
    let mut parts = vec![
        (ArriveWrites::age, newcomer.age.to_words()),
        (
            ArriveWrites::dwarf,
            Mind {
                aid: Entity::NONE,
                tool: Entity::NONE,
                ..Mind::default()
            }
            .to_words(),
        ),
        (
            ArriveWrites::thought,
            Thought {
                habit: u32::MAX,
                first: u32::MAX,
                second: u32::MAX,
                third: u32::MAX,
                ..Thought::default()
            }
            .to_words(),
        ),
        (
            ArriveWrites::water,
            Water {
                amount: 0,
                most: physique.most_water,
            }
            .to_words(),
        ),
        (ArriveWrites::seep, Seep { rate: body_fill }.to_words()),
        (
            ArriveWrites::sweat,
            Sweat {
                amount: 1,
                every: physique.sweat,
            }
            .to_words(),
        ),
        (
            ArriveWrites::rest,
            Rest {
                amount: physique.rest,
                most: physique.most_rest,
                asleep: false,
            }
            .to_words(),
        ),
        (ArriveWrites::drink, Drink { from: Entity::NONE }.to_words()),
        (ArriveWrites::lie, Lie::default().to_words()),
        // An account with the treasury, nothing owed either way (D-164).
        (ArriveWrites::account, Account::default().to_words()),
        (
            ArriveWrites::leisure,
            Leisure {
                amount: 4000,
                most: 6000,
            }
            .to_words(),
        ),
        (ArriveWrites::temper, newcomer.temper.to_words()),
        (ArriveWrites::sex, newcomer.sex.to_words()),
        (ArriveWrites::mood, Mood::default().to_words()),
        (ArriveWrites::skill, newcomer.skill.to_words()),
        (
            ArriveWrites::light,
            Light {
                radius: newcomer.lamp.0,
                fuel: newcomer.lamp.1,
                most: newcomer.lamp.1,
            }
            .to_words(),
        ),
        (
            ArriveWrites::energy,
            Energy {
                amount: 0,
                most: physique.most_energy,
            }
            .to_words(),
        ),
        (ArriveWrites::grow, Grow { rate: body_fill }.to_words()),
        (ArriveWrites::exertion, Exertion::default().to_words()),
        (ArriveWrites::toil, Toil::default().to_words()),
        (ArriveWrites::crafting, Crafting::default().to_words()),
        (
            ArriveWrites::errand,
            Errand {
                item: Entity::NONE,
                into: Entity::NONE,
                ..Errand::default()
            }
            .to_words(),
        ),
        (ArriveWrites::intent, Intent::default().to_words()),
        (
            ArriveWrites::role,
            Role {
                held: crate::trades::bit(newcomer.role),
                whom: Entity::NONE,
                ..Role::default()
            }
            .to_words(),
        ),
        (ArriveWrites::shove, Shove::default().to_words()),
        (
            ArriveWrites::barter,
            Barter {
                offer: Entity::NONE,
                ..Barter::default()
            }
            .to_words(),
        ),
        (ArriveWrites::looks, newcomer.looks.to_words()),
        (
            ArriveWrites::name,
            Name {
                index: newcomer.name,
            }
            .to_words(),
        ),
        (
            ArriveWrites::chatter,
            Chatter {
                company: 1000,
                most: 1000,
                spoke: 0,
                last: Entity::NONE,
                bargain: Entity::NONE,
                bargained: 0,
            }
            .to_words(),
        ),
        (
            ArriveWrites::walker,
            Walker {
                x,
                y,
                z,
                period: 5,
                ..Walker::default()
            }
            .to_words(),
        ),
        (ArriveWrites::destination, Destination::default().to_words()),
        (
            ArriveWrites::position,
            Position {
                z,
                ..Position::at(x, y)
            }
            .to_words(),
        ),
        (
            ArriveWrites::arrival,
            Arrival {
                stage: 0,
                mother: newcomer.parents.0,
                father: newcomer.parents.1,
            }
            .to_words(),
        ),
        (
            ArriveWrites::piece,
            Piece {
                index: 0,
                of: Entity::NONE,
            }
            .to_words(),
        ),
    ];
    parts.extend(
        newcomer
            .grown
            .map(|until| (ArriveWrites::youth, Youth { until }.to_words())),
    );
    parts.extend(
        newcomer
            .nature
            .map(|nature| (ArriveWrites::nature, nature.to_words())),
    );
    let scars = newcomer.scars;
    let maimed = Maimed {
        scars,
        ..Maimed::default()
    };
    parts.extend((scars > 0).then(|| (ArriveWrites::maimed, maimed.to_words())));
    parts
}

/// The components of the plan's piece at `index`, of the newcomer
/// `root` standing at `at`, put on `on`; a thing it knows of, `knows`,
/// held by the hand `by`. A limb lends the strength the plan says, in
/// the newcomer's `strength` hundredths of it (D-162).
pub fn piece(
    (plan, physique, strength, (body_fill, part_fill)): (&[Planned], &Physique, u32, Fills),
    (index, what): (usize, What),
    root: Entity,
    on: Entity,
    at: Spot,
    held: (Entity, Entity),
) -> Parts {
    let (x, y, z) = at;
    let mark = (
        ArriveWrites::piece,
        Piece {
            index: u32::try_from(index).unwrap_or(u32::MAX),
            of: root,
        }
        .to_words(),
    );
    let link = |how| (ArriveWrites::attached, Attached { to: on, how }.to_words());
    let shown = (
        ArriveWrites::position,
        Position {
            z,
            ..Position::at(x, y)
        }
        .to_words(),
    );
    let (energy, _) = fill(plan, physique, index);
    let mut parts = match what {
        What::Part(limb, organ) => {
            let mut parts = vec![
                link(common_components::hold::PART),
                (
                    ArriveWrites::health,
                    Health {
                        amount: physique.health,
                        most: physique.health,
                    }
                    .to_words(),
                ),
                (ArriveWrites::harm, Harm::default().to_words()),
                (
                    ArriveWrites::energy,
                    Energy {
                        amount: 0,
                        most: if organ == Organ::Stomach {
                            physique.stomach
                        } else {
                            physique.part_most_energy
                        },
                    }
                    .to_words(),
                ),
                (
                    ArriveWrites::upkeep,
                    Upkeep {
                        amount: 1,
                        every: physique.burn,
                    }
                    .to_words(),
                ),
                (
                    ArriveWrites::water,
                    Water {
                        amount: 0,
                        most: physique.part_most_water,
                    }
                    .to_words(),
                ),
                (ArriveWrites::seep, Seep { rate: part_fill }.to_words()),
                (
                    ArriveWrites::sweat,
                    Sweat {
                        amount: 1,
                        every: physique.part_sweat,
                    }
                    .to_words(),
                ),
            ];
            if energy > 0 {
                parts.push((ArriveWrites::grow, Grow { rate: part_fill }.to_words()));
            }
            if let Some((kind, brawn)) = limb {
                parts.push((ArriveWrites::limb, Limb { kind }.to_words()));
                if brawn > 0 {
                    let amount = nature::paced(brawn, strength);
                    parts.push((ArriveWrites::brawn, Brawn { amount }.to_words()));
                }
            }
            let idle = || Grip {
                item: Entity::NONE,
                into: Entity::NONE,
                ..Grip::default()
            };
            parts.extend(match organ {
                Organ::Plain => vec![],
                Organ::Head => vec![(ArriveWrites::vital, Vital::default().to_words())],
                Organ::Heart => vec![
                    (ArriveWrites::heart, Heart::default().to_words()),
                    (ArriveWrites::vital, Vital::default().to_words()),
                ],
                Organ::Stomach => vec![(ArriveWrites::stomach, Stomach::default().to_words())],
                Organ::Mouth => vec![(ArriveWrites::mouth, Mouth::default().to_words())],
                Organ::Eye => vec![(ArriveWrites::eye, Eye::default().to_words())],
                Organ::Ear => vec![(ArriveWrites::ear, Ear::default().to_words())],
                Organ::Foot => vec![(ArriveWrites::foot, Foot::default().to_words())],
                Organ::Hand => vec![
                    (ArriveWrites::hand, Hand { grip: 4000 }.to_words()),
                    (ArriveWrites::grip, idle().to_words()),
                    (
                        ArriveWrites::deed,
                        Deed {
                            item: Entity::NONE,
                            into: Entity::NONE,
                            ..Deed::default()
                        }
                        .to_words(),
                    ),
                ],
            });
            parts
        }
        What::Fat => vec![
            (ArriveWrites::fat, Fat::default().to_words()),
            link(common_components::hold::PART),
            (
                ArriveWrites::energy,
                Energy {
                    amount: 0,
                    most: physique.most_fat,
                }
                .to_words(),
            ),
            (ArriveWrites::grow, Grow { rate: part_fill }.to_words()),
        ],
        What::Face => vec![
            (ArriveWrites::face, Face { look: 2 }.to_words()),
            link(common_components::hold::PART),
            shown,
        ],
        What::Fond => vec![
            (ArriveWrites::fond, Fond::default().to_words()),
            (ArriveWrites::hide, Hide { hidden: true }.to_words()),
            link(common_components::hold::PART),
            shown,
        ],
        What::Thing(kind, room, how, water_room) => {
            // Its own, as all see (D-164).
            let mut parts = vec![
                (ArriveWrites::stack, Stack { kind, count: 1 }.to_words()),
                (ArriveWrites::owner, Owner { by: root }.to_words()),
                link(how),
                (ArriveWrites::tile, Tile { x, y, z }.to_words()),
                shown,
            ];
            if room > 0 {
                parts.push((
                    ArriveWrites::container,
                    Container {
                        capacity: room,
                        items: false,
                    }
                    .to_words(),
                ));
            }
            if water_room > 0 {
                parts.push((
                    ArriveWrites::water,
                    Water {
                        amount: 0,
                        most: water_room,
                    }
                    .to_words(),
                ));
                parts.push((ArriveWrites::drink, Drink { from: Entity::NONE }.to_words()));
                parts.push((ArriveWrites::seep, Seep { rate: body_fill }.to_words()));
            }
            parts
        }
        What::Knows(..) => vec![(
            ArriveWrites::recall,
            Recall {
                who: root,
                what: held.0,
                by: held.1,
                x,
                y,
                z,
                how: HELD,
                mine: true,
                told: Entity::NONE,
                ..Recall::default()
            }
            .to_words(),
        )],
    };
    parts.push(mark);
    parts
}

/// Of the roles none of the `held` has, the one whose work the colony
/// asks for most aloud, by `wants`, each a kind and its bid; asked for
/// nothing, the first of `wanted` none has; none with every one held.
pub fn wanted_role(held: &BTreeSet<u32>, recipes: &[Recipe], wants: &[(u32, u32)]) -> Option<u32> {
    let mut asked: BTreeMap<u32, u64> = BTreeMap::new();
    for &(kind, bid) in wants {
        for recipe in recipes.iter().filter(|recipe| recipe.makes == kind) {
            let total = asked.entry(recipe.role).or_insert(0);
            *total = total.saturating_add(u64::from(bid.max(1)));
        }
    }
    asked
        .into_iter()
        .filter(|(role, _)| !held.contains(role))
        .max_by_key(|&(role, bid)| (bid, std::cmp::Reverse(role)))
        .map(|(role, _)| role)
        .or_else(|| {
            [
                roles::MINER,
                roles::MASON,
                roles::SMITH,
                roles::COOK,
                roles::BREWER,
                roles::CARPENTER,
                roles::SCRIBE,
            ]
            .into_iter()
            .find(|role| !held.contains(role))
        })
}

/// The role one more newcomer comes with, to a colony whose dwarves hold
/// `held`, those come with it counted (D-488): before, a group came all
/// of one trade, eight cooks to a colony with no kitchen. A miner's while
/// fewer than a third mine, digging for ore first (D-151); or else that
/// the colony is shortest of hands for; or one none has, as
/// `wanted_role`; or that with the most work waiting beyond its hands; or
/// a miner's.
pub fn role_for(
    held: &[u32],
    calls: &trades::Calls,
    recipes: &[Recipe],
    wants: &[(u32, u32)],
    asks: trades::Asks,
) -> u32 {
    let holding = trades::holders(held);
    let miners = holding.get(&roles::MINER).copied().unwrap_or(0);
    if usize::try_from(miners).unwrap_or(0).saturating_mul(3) < held.len() {
        return roles::MINER;
    }
    let balance = trades::balance(held, calls, asks);
    let first_of = |lack: fn(&trades::Stand) -> i64| {
        balance
            .iter()
            .map(|(&role, stand)| (lack(stand), std::cmp::Reverse(role)))
            .filter(|&(by, _)| by > 0)
            .max()
            .map(|(_, std::cmp::Reverse(role))| role)
    };
    first_of(|stand| stand.by)
        .or_else(|| wanted_role(&holding.into_keys().collect(), recipes, wants))
        .or_else(|| first_of(|stand| stand.beyond))
        .unwrap_or(roles::MINER)
}

//! Newcomers (D-145): migrants drawn to a colony that does well, and
//! children born to two dwarves fond of each other.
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
//! and watered on the whole, none spent, and is content, two dwarves fond
//! of each other, both content, with no child yet growing up, have one,
//! which grows up at play and starts work once grown.

use super::*;

/// The arrive kernel. Settings, each defaulting to the constant of its
/// name: `look_every`, the ticks between looks for a newcomer (`every`
/// being the engine's, how often a system runs); `odds`, one
/// look in so many brings one; `food`, the energy in food no dwarf
/// carries for each dwarf, and
/// `mood`, the dwarves' mood, on average, the colony wants for one;
/// `bond`, the regard two dwarves have for each other each way to have
/// a child; `grow_up`, the ticks a child takes to grow up; `most`, the
/// most dwarves; and `gate_x` and `gate_y`, where migrants come in.
pub struct Arrive;

/// What weighs in how the colony stands (D-153), as `arrive`'s settings
/// say (D-390): its dwarves' mood on average, by a `mood_share`th; more
/// or less by `fed` for whether they are fed and watered, by `bedded` for
/// beds for all and by `stocked` for food in store; less `loss` for each
/// dead since the last look. Word of it carries a `carries`th of the way
/// from what was said before.
#[derive(Clone, Copy)]
pub(crate) struct Standing {
    pub(crate) mood_share: i32,
    pub(crate) fed: i32,
    pub(crate) bedded: i32,
    pub(crate) stocked: i32,
    pub(crate) loss: i32,
    pub(crate) carries: i32,
}

impl Standing {
    /// The weights `setting` gives, each by its key; `UNTUNED` if one is
    /// missing.
    pub(crate) fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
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
pub(crate) fn standing(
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
pub(crate) fn heard(said: Renown, stands: i32, carries: i32) -> i32 {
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
pub(crate) fn drawn(renown: i32, draw: u32, odds: u32) -> bool {
    let renown = u32::try_from(renown).unwrap_or(0);
    draw.checked_rem(odds.max(1).saturating_mul(1000))
        .is_some_and(|draw| draw < renown)
}

/// How many migrants come at once to a colony as well spoken of as
/// `renown` (D-424): one, and one more for each `group_renown` of it.
pub(crate) fn group(renown: i32, group_renown: i32) -> u32 {
    let more = renown.max(0).checked_div(group_renown.max(1)).unwrap_or(0);
    u32::try_from(more).unwrap_or(0).saturating_add(1)
}

/// How many draws a newcomer's nature takes at most, so that each of a
/// group draws its own (D-424). Not tuning: room enough for its traits.
const DRAWS: u32 = 100;

/// What a piece of a newcomer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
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

/// What else a part of the body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Organ {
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
type Planned = (usize, What);

/// How a thing is held in a hand.
const HELD: u32 = common_components::hold::HELD;

/// The layer of the plan's piece at `index`: one past the piece it is
/// on, the body being 0; the plan's first piece, unused, standing for
/// the body.
pub(crate) fn stage(plan: &[Planned], index: usize) -> u32 {
    if index == 0 {
        return 0;
    }
    let (on, _) = plan.get(index).copied().unwrap_or((0, What::Fat));
    stage(plan, on).saturating_add(1)
}

/// The plan of a creature's body and belongings, as its world's Anatomy
/// entities say (D-157), by their index: the first place the body
/// itself.
pub(crate) fn plan_of(anatomy: ColumnRef<'_>) -> Vec<Planned> {
    let mut pieces: Vec<Anatomy> = entries(anatomy)
        .map(|(_, words)| Anatomy::read(words))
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
pub(crate) type Fills = (u32, u32);

/// What a creature's body holds, as the world's Physique says (D-158).
pub(crate) fn physique_of(physique: ColumnRef<'_>) -> Physique {
    entries(physique)
        .next()
        .map(|(_, words)| Physique::read(words))
        .unwrap_or_default()
}

/// The energy and water a piece at `index` fills to from the earth,
/// the body's at 0, as its `body` holds (D-158).
pub(crate) fn fill(plan: &[Planned], body: &Physique, index: usize) -> (u32, u32) {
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
        temper: crate::Temper,
        pastime: crate::Pastime,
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
    }
}

/// The components of a thing spawned, each by its column.
type Parts = Vec<(u32, Vec<u32>)>;

/// A newcomer's body: who it is, where, what it does best, its temper
/// and nature (D-162), and, born in the colony, its parents and when it
/// grows up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Newcomer {
    pub(crate) at: Spot,
    pub(crate) role: u32,
    pub(crate) name: u32,
    pub(crate) temper: Temper,
    pub(crate) nature: Option<Nature>,
    pub(crate) parents: (Entity, Entity),
    pub(crate) grown: Option<u32>,
    /// How far the lamp it carries lights (D-427), and the fuel it holds,
    /// full (D-428).
    pub(crate) lamp: (u32, u32),
}

/// The components of a newcomer's body, as it comes, empty of energy and
/// water and filling from the earth, to hold what its `physique` says.
/// It fills `body_fill` a tick, of `(body_fill, part_fill)`.
pub(crate) fn body(newcomer: &Newcomer, physique: &Physique, (body_fill, _): Fills) -> Parts {
    let (x, y, z) = newcomer.at;
    let mut parts = vec![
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
        (ArriveWrites::mood, Mood::default().to_words()),
        (ArriveWrites::skill, Skill::default().to_words()),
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
                period: 4,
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
    parts
}

/// The components of the plan's piece at `index`, of the newcomer
/// `root` standing at `at`, put on `on`; a thing it knows of, `knows`,
/// held by the hand `by`. A limb lends the strength the plan says, in
/// the newcomer's `strength` hundredths of it (D-162).
pub(crate) fn piece(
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
/// nothing, the first of `wanted` none has; with every one held, a
/// miner's.
pub(crate) fn wanted_role(held: &BTreeSet<u32>, recipes: &[Recipe], wants: &[(u32, u32)]) -> u32 {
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
        .unwrap_or(roles::MINER)
}

impl CpuKernel for Arrive {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = ArriveReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let (every, odds, food, grow_up, most): (u32, u32, u32, u32, u32) = (
            tuned(kernel, "look_every")?,
            tuned(kernel, "odds")?,
            tuned(kernel, "food")?,
            tuned(kernel, "grow_up")?,
            tuned(kernel, "most")?,
        );
        let (mood_wanted, bond): (i32, i32) = (tuned(kernel, "mood")?, tuned(kernel, "bond")?);
        // How much better word of the colony brings one more migrant with
        // the first (D-424).
        let group_renown: i32 = tuned::<i32>(kernel, "group_renown")?.max(1);
        let gate: (i32, i32, i32) = (tuned(kernel, "gate_x")?, tuned(kernel, "gate_y")?, 0);
        let fills: Fills = (tuned(kernel, "body_fill")?, tuned(kernel, "part_fill")?);
        // The lamp a newcomer carries (D-427).
        let lamp: (u32, u32) = (tuned(kernel, "lamp_light")?, tuned(kernel, "lamp_fuel")?);
        let weights = Standing::of(|key| kernel.setting_given(key))?;
        let even = mind::even(|key| kernel.setting_given(key))?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let alive = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let thing = |slot: u32| entity(generations, slot);
        // A newcomer's body and belongings, as the world's anatomy says
        // (D-157).
        let plan = plan_of(reading.anatomy);
        let physique = physique_of(reading.physique);
        // What natures are drawn within and from (D-162): the roles, the
        // kinds of food and of pastime of the catalogue's.
        let bounds = nature::natures_of(reading.natures);
        let kinds_with = |column: ColumnRef<'_>| -> Vec<u32> {
            entries(column)
                .filter_map(|(slot, _)| {
                    reading.kind.get(slot).map(|words| Kind::read(words).number)
                })
                .collect()
        };
        let choices = nature::Choices {
            roles: crate::trades::talents(),
            foods: kinds_with(reading.edible),
            pastimes: kinds_with(reading.pastime),
        };
        let strength = |slot: u32| {
            reading
                .nature
                .get(slot)
                .map_or(nature::PLAIN, |words| Nature::read(words).strength)
        };
        // Each piece of a newcomer, by its newcomer and place in the plan.
        let pieces: BTreeMap<(u32, u32), u32> = entries(reading.piece)
            .map(|(slot, words)| {
                let piece = Piece::read(words);
                let of = if piece.of == Entity::NONE {
                    slot
                } else {
                    piece.of.slot
                };
                ((of, piece.index), slot)
            })
            .collect();
        // The colony's dwarves: bodies with minds of no other species
        // (D-157).
        let dwarves: Vec<u32> = entries(reading.dwarf)
            .map(|(slot, _)| slot)
            .filter(|&slot| reading.species.get(slot).is_none())
            .collect();
        let living: Vec<u32> = dwarves
            .iter()
            .copied()
            .filter(|&slot| alive.lives(slot))
            .collect();
        let spot = |slot: u32| {
            reading
                .walker
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
        };
        let Some(ArriveWrites {
            arrival: arrivals,
            youth: youths,
            grow: grows,
            seep: seeps,
            renown: renowns,
            ..
        }) = ArriveWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // Each newcomer still arriving gains its next layer, or, whole,
        // is done arriving.
        for (slot, words) in arrivals.entries() {
            let mut arrival = Arrival::read(words);
            let next = arrival.stage.saturating_add(1);
            let at = spot(slot).unwrap_or(gate);
            let root = thing(slot);
            let of = |index: usize| {
                pieces
                    .get(&(slot, u32::try_from(index).unwrap_or(u32::MAX)))
                    .map(|&piece| thing(piece))
            };
            let layer: Vec<(usize, Planned)> = plan
                .iter()
                .copied()
                .enumerate()
                .skip(1)
                .filter(|&(index, _)| stage(&plan, index) == next)
                .collect();
            if layer.is_empty() {
                commands.push(PluginCommand::Remove {
                    entity: root,
                    write: ArriveWrites::arrival,
                });
                continue;
            }
            for (index, (on, what)) in layer {
                let on = if on == 0 { Some(root) } else { of(on) };
                let held = match what {
                    What::Knows(what, by) => of(what).zip(of(by)),
                    _ => Some((Entity::NONE, Entity::NONE)),
                };
                let made = on.zip(held).map(|(on, held)| {
                    piece(
                        (&plan, &physique, strength(slot), fills),
                        (index, what),
                        root,
                        on,
                        at,
                        held,
                    )
                });
                commands.extend(made.map(PluginCommand::Spawn));
            }
            // Come, it is noted, and born, each parent is its kin (D-146).
            if next == 1 {
                let (what, other) = if arrival.mother == Entity::NONE {
                    (chronicle::ARRIVED, Entity::NONE)
                } else {
                    (chronicle::BORN, arrival.mother)
                };
                let noted = note(root, what, other, now, 0);
                commands.push(PluginCommand::Spawn(vec![(
                    ArriveWrites::note,
                    noted.to_words(),
                )]));
                for parent in [arrival.mother, arrival.father]
                    .into_iter()
                    .filter(|&parent| parent != Entity::NONE)
                {
                    let kin = Kin {
                        parent,
                        child: root,
                    };
                    commands.push(PluginCommand::Spawn(vec![(
                        ArriveWrites::kin,
                        kin.to_words(),
                    )]));
                }
            }
            // Born, it and its parents are fond of each other.
            if next == 1 {
                for parent in [arrival.mother, arrival.father]
                    .into_iter()
                    .filter(|&parent| parent != Entity::NONE)
                {
                    for (who, whom) in [(parent, root), (root, parent)] {
                        let regard = Regard {
                            who,
                            whom,
                            warmth: bond.saturating_mul(2),
                        };
                        commands.push(PluginCommand::Spawn(vec![(
                            ArriveWrites::regard,
                            regard.to_words(),
                        )]));
                    }
                }
            }
            arrival.stage = next;
            arrival.write(words);
        }
        // Each piece filled from the earth stops drawing on it.
        for (&(_, index), &slot) in &pieces {
            let index = usize::try_from(index).unwrap_or(usize::MAX);
            let (energy, water) = fill(&plan, &physique, index);
            let has = |column: ColumnRef<'_>| {
                column
                    .get(slot)
                    .and_then(|words| words.first().copied())
                    .unwrap_or(0)
            };
            if grows.slots.binary_search(&slot).is_ok() && has(reading.energy) >= energy {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::grow,
                });
            }
            if seeps.slots.binary_search(&slot).is_ok() && has(reading.water) >= water {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::seep,
                });
            }
        }
        // A child grown up goes to work.
        for (slot, words) in youths.entries() {
            if Youth::read(words).until <= now {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::youth,
                });
            }
        }
        // Now and then, a newcomer, if the colony does well: a bed for
        // each, which the plan then builds the newcomer, food in its stores, its dwarves content, no other
        // arriving and room for more.
        // Not at the start (D-426): with the likelier odds, a newcomer
        // walked in on the first tick.
        let looking = now > 0
            && now.checked_rem(every.max(1)) == Some(0)
            && arrivals.slots.is_empty()
            && u32::try_from(living.len()).unwrap_or(u32::MAX) < most;
        if looking {
            // A Bed holds no words, so its column is read by its slots.
            let beds = reading
                .bed
                .slots
                .iter()
                .filter(|&&slot| links.of(slot).is_none_or(|link| link.how == LOOSE))
                .count();
            // The energy in food no dwarf carries: growing, lying about, or
            // in a store.
            let stored = reading
                .stack
                .slots
                .iter()
                .filter(|&&item| catalogue.edible(item))
                .filter(|&&item| reading.dwarf.get(links.root(item).0).is_none())
                .filter_map(|&item| {
                    reading
                        .energy
                        .get(item)
                        .map(|words| Energy::read(words).amount)
                })
                .fold(0_u32, u32::saturating_add);
            let moods: Vec<i32> = living
                .iter()
                .filter_map(|&slot| reading.mood.get(slot).map(|words| Mood::read(words).level))
                .collect();
            let content = i64::from(mood_wanted)
                .saturating_mul(i64::try_from(moods.len()).unwrap_or(i64::MAX))
                <= moods.iter().map(|&mood| i64::from(mood)).sum::<i64>();
            // Fed and watered: on the whole half full of each, and none
            // spent.
            let fill_of = |column: ColumnRef<'_>| {
                living.iter().filter_map(|&slot| column.get(slot)).fold(
                    (0_u64, 0_u64, false),
                    |(amount, most, spent), words| {
                        let has = words.first().copied().unwrap_or(0);
                        let room = words.get(1).copied().unwrap_or(0);
                        (
                            amount.saturating_add(u64::from(has)),
                            most.saturating_add(u64::from(room)),
                            spent || has == 0,
                        )
                    },
                )
            };
            let well = |(amount, most, spent): (u64, u64, bool)| {
                !spent && amount.saturating_mul(2) >= most
            };
            let fed = well(fill_of(reading.energy)) && well(fill_of(reading.water));
            let enough = u32::try_from(living.len())
                .unwrap_or(u32::MAX)
                .saturating_mul(food);
            let thriving = beds >= living.len() && stored >= enough && content && fed;
            // What is said of the colony (D-153): how it stands now, and
            // word of it, a quarter of the way there.
            let mood = moods
                .iter()
                .map(|&mood| i64::from(mood))
                .sum::<i64>()
                .checked_div(i64::try_from(moods.len()).unwrap_or(1).max(1))
                .and_then(|mood| i32::try_from(mood).ok())
                .unwrap_or(0);
            let dead =
                u32::try_from(dwarves.len().saturating_sub(living.len())).unwrap_or(u32::MAX);
            let said = renowns
                .entries()
                .map(|(_, words)| Renown::read(words))
                .next()
                .unwrap_or_default();
            let stands = standing(
                mood,
                (fed, beds >= living.len(), stored >= enough),
                dead.saturating_sub(said.dead),
                weights,
            );
            let renown = heard(said, stands, weights.carries);
            for (_, words) in renowns.entries() {
                Renown {
                    stands,
                    renown,
                    dead,
                    looks: said.looks.saturating_add(1),
                }
                .write(words);
            }
            let youth_growing = !youths.slots.is_empty();
            let lucky = |salt| random_u32(seed, tick, salt, 9).checked_rem(odds.max(1)) == Some(0);
            let recipes: Vec<Recipe> = entries(reading.recipe)
                .map(|(_, words)| Recipe::read(words))
                .filter(|recipe| !recipe.mends)
                .collect();
            let wants: Vec<(u32, u32)> = living
                .iter()
                .filter_map(|&slot| reading.barter.get(slot).map(Barter::read))
                .filter_map(|barter| (barter.want != 0).then_some((barter.want, barter.bid)))
                .collect();
            let roles_held: Vec<u32> = living
                .iter()
                .filter_map(|&slot| reading.role.get(slot).map(|words| Role::read(words).held))
                .collect();
            let held: BTreeSet<u32> = (0..u32::try_from(roles::NAMES.len()).unwrap_or(u32::MAX))
                .filter(|&role| roles_held.iter().any(|&of| crate::trades::holds(of, role)))
                .collect();
            // While fewer than a third of the colony mine, a newcomer
            // comes to mine, digging for ore first (D-151).
            let miners = roles_held
                .iter()
                .filter(|&&of| crate::trades::holds(of, roles::MINER))
                .count();
            let short_of_miners = miners.saturating_mul(3) < roles_held.len();
            let name = entries(reading.name)
                .map(|(_, words)| Name::read(words).index.saturating_add(1))
                .max()
                .unwrap_or(0);
            let role = if short_of_miners {
                roles::MINER
            } else {
                wanted_role(&held, &recipes, &wants)
            };
            // What a newcomer is (D-162): drawn within its species'
            // bounds; born, taking after its parents; even-tempered and
            // plain where the world says nothing of natures.
            // The `nth` of those who come at once draws its own (D-424):
            // before, a group came as one dwarf thrice, name and all.
            let fresh = |nth: u32| {
                let roll = |salt: u32| {
                    random_u32(seed, tick, salt.wrapping_add(nth.wrapping_mul(DRAWS)), 10)
                };
                bounds.map(|bounds| nature::draw(&bounds, &choices, role, &roll))
            };
            let roll = |salt: u32| random_u32(seed, tick, salt, 10);
            let made_of = |parent: Entity| {
                let temper = Temper::read(reading.temper.get(parent.slot)?);
                Some((temper, Nature::read(reading.nature.get(parent.slot)?)))
            };
            let newcomer = |at, (mother, father): (Entity, Entity), grown, nth: u32| {
                let (temper, nature) = made_of(mother)
                    .zip(made_of(father))
                    .map(|parents| nature::inherit(parents, &choices, &roll))
                    .or(fresh(nth))
                    .map_or((even, None), |(temper, nature)| (temper, Some(nature)));
                Newcomer {
                    at,
                    role,
                    name: name.saturating_add(nth),
                    temper,
                    nature,
                    parents: (mother, father),
                    grown,
                    lamp,
                }
            };
            // Two content dwarves, grown, each fond of the other: the
            // fondest pair.
            let warmth: BTreeMap<(u32, u32), i32> = entries(reading.regard)
                .map(|(_, words)| Regard::read(words))
                .map(|regard| ((regard.who.slot, regard.whom.slot), regard.warmth))
                .collect();
            let grown = |slot: &u32| youths.slots.binary_search(slot).is_err();
            let glad = |slot: u32| {
                reading
                    .mood
                    .get(slot)
                    .is_some_and(|words| Mood::read(words).level >= 0)
            };
            let pair = living
                .iter()
                .copied()
                .filter(grown)
                .filter(|&slot| glad(slot))
                .flat_map(|a| {
                    living
                        .iter()
                        .copied()
                        .filter(move |&b| b > a)
                        .map(move |b| (a, b))
                })
                .filter(|&(_, b)| grown(&b) && glad(b))
                .filter_map(|(a, b)| {
                    let each = warmth.get(&(a, b))?.min(warmth.get(&(b, a))?);
                    (*each >= bond).then_some((*each, a, b))
                })
                .max_by_key(|&(each, a, b)| (each, std::cmp::Reverse((a, b))));
            let born = pair
                .filter(|_| thriving && !youth_growing && lucky(2))
                .and_then(|(_, a, b)| Some((a, b, spot(a)?)));
            if let Some((mother, father, at)) = born {
                let child = newcomer(
                    at,
                    (thing(mother), thing(father)),
                    Some(now.saturating_add(grow_up)),
                    0,
                );
                commands.push(PluginCommand::Spawn(body(&child, &physique, fills)));
            } else if drawn(renown, random_u32(seed, tick, 3, 9), odds) {
                // A small group, the larger the better the colony is spoken
                // of, never past its most (D-424).
                let room = most.saturating_sub(u32::try_from(living.len()).unwrap_or(u32::MAX));
                for nth in 0..group(renown, group_renown).min(room) {
                    let comer = newcomer(gate, (Entity::NONE, Entity::NONE), None, nth);
                    commands.push(PluginCommand::Spawn(body(&comer, &physique, fills)));
                }
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// How the colony stands, as `arrive`'s settings weigh it.
    fn weights() -> Standing {
        Standing::of(|key| crate::tuning::given::setting("arrive", key)).unwrap()
    }

    use super::*;

    #[test]
    fn the_better_word_of_the_colony_goes_the_more_come_at_once() {
        // D-424.
        assert_eq!(group(0, 300), 1);
        assert_eq!(group(299, 300), 1);
        assert_eq!(group(650, 300), 3);
        assert_eq!(group(-50, 300), 1);
    }

    #[test]
    fn how_the_colony_stands_is_its_mood_its_needs_met_and_its_dead() {
        // Glad, fed, bedded and stocked.
        assert_eq!(standing(400, (true, true, true), 0, weights()), 600);
        // Gloomy, hungry, with no beds nor stores: as ill as can be.
        assert_eq!(standing(-2000, (false, false, false), 0, weights()), -900);
        // Each death since the last look weighs heavily.
        assert_eq!(standing(400, (true, true, true), 2, weights()), 0);
        assert_eq!(standing(0, (false, false, false), 9, weights()), -1000);
    }

    #[test]
    fn word_of_the_colony_goes_a_quarter_of_the_way_to_how_it_stands() {
        let first = Renown::default();
        assert_eq!(heard(first, 600, weights().carries), 600);
        let said = Renown {
            renown: 600,
            looks: 1,
            ..Renown::default()
        };
        assert_eq!(heard(said, -200, weights().carries), 400);
        assert_eq!(heard(said, 600, weights().carries), 600);
    }

    #[test]
    fn a_migrant_comes_the_likelier_the_better_the_colony_is_spoken_of() {
        assert!(drawn(600, 599, 1));
        assert!(!drawn(600, 600, 1));
        // With odds of two, a draw from two thousand.
        assert!(!drawn(600, 1599, 2));
        assert!(drawn(600, 2599, 2));
        // Spoken ill of, nobody comes.
        assert!(!drawn(-300, 0, 1));
    }

    /// The values of each of the colony's world's `component`s, in its
    /// order, as `data/creatures/dwarf.ron` made them (D-157).
    fn in_world(component: &str) -> Vec<Vec<u32>> {
        let world = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/world.ron"),
        )
        .unwrap();
        world
            .lines()
            .filter(|line| line.contains(&format!("\"{component}\": {{")))
            .map(|line| {
                line.split("Int(")
                    .skip(1)
                    .map(|value| value.split(')').next().unwrap().parse().unwrap())
                    .collect()
            })
            .collect()
    }

    /// What the dwarf's body holds, as the colony's world has it (D-158).
    fn dwarf_physique() -> Physique {
        Physique::read(&in_world("Physique")[0])
    }

    /// The dwarf's plan, as the colony's world has it from
    /// `data/creatures/dwarf.ron` (D-157).
    fn dwarf_plan() -> Vec<Planned> {
        let pieces = in_world("Anatomy");
        let rows: Vec<(u32, &[u32])> = (1..).zip(pieces.iter().map(Vec::as_slice)).collect();
        let words = u32::try_from(Anatomy::WORDS).unwrap();
        plan_of(antwika_test_kit::column(words, &rows).view())
    }

    #[test]
    fn a_newcomer_is_made_a_layer_at_a_time_each_piece_after_what_it_is_on() {
        let plan = dwarf_plan();
        assert!(
            plan.iter()
                .enumerate()
                .skip(1)
                .all(|(index, &(on, _))| on < index)
        );
        assert_eq!(stage(&plan, 1), 1, "its chest on its body");
        assert_eq!(stage(&plan, 30), 5, "its pick in its hand");
        assert_eq!(stage(&plan, 33), 6, "what it knows of its pick");
        let body = dwarf_physique();
        assert_eq!(fill(&plan, &body, 0), (2000, 1800), "its body fills most");
        assert_eq!(fill(&plan, &body, 12), (0, 40), "its stomach, no energy");
        assert_eq!(fill(&plan, &body, 10), (0, 1200), "its waterskin, full");
        assert_eq!(fill(&plan, &body, 4), (0, 0), "its pack, nothing");
        assert_eq!(fill(&plan, &body, 28), (300, 0), "its fat, energy only");
    }

    #[test]
    fn a_newcomers_limbs_lend_strength_in_the_hundredths_its_nature_has() {
        let plan = dwarf_plan();
        let body = dwarf_physique();
        // Its chest, which the dwarf's file has lend 4000.
        let brawn = |strength| {
            piece(
                (&plan, &body, strength, (60, 2)),
                (1, plan[1].1),
                Entity::NONE,
                Entity::NONE,
                (0, 0, 0),
                (Entity::NONE, Entity::NONE),
            )
            .into_iter()
            .find(|&(column, _)| column == ArriveWrites::brawn)
            .map(|(_, words)| Brawn::read(&words).amount)
        };
        assert_eq!(brawn(nature::PLAIN), Some(4000));
        assert_eq!(brawn(120), Some(4800));
        assert_eq!(brawn(80), Some(3200));
    }

    #[test]
    fn a_newcomer_comes_with_its_nature_and_the_world_bounds_a_dwarfs() {
        let comer = |nature| Newcomer {
            at: (0, 0, 0),
            role: 0,
            name: 0,
            temper: mind::even(|key| crate::tuning::given::setting("arrive", key)).unwrap(),
            nature,
            parents: (Entity::NONE, Entity::NONE),
            grown: None,
            lamp: (2, 6000),
        };
        let its_nature = |nature| {
            body(&comer(nature), &dwarf_physique(), (60, 2))
                .into_iter()
                .find(|&(column, _)| column == ArriveWrites::nature)
                .map(|(_, words)| Nature::read(&words))
        };
        let nature = Nature {
            knack: 3,
            strength: 110,
            ..Nature::default()
        };
        assert_eq!(its_nature(Some(nature)), Some(nature));
        assert_eq!(its_nature(None), None, "plain, it has none");
        // The bounds, after its Physique on the same entity, as its file
        // says.
        let bounds = Natures::read(&in_world("Natures")[0][Physique::WORDS..]);
        assert_eq!(
            (
                bounds.work_least,
                bounds.work_most,
                bounds.strength_least,
                bounds.strength_most
            ),
            (100, 220, 80, 125)
        );
    }

    #[test]
    fn a_migrant_brings_the_trade_the_colony_asks_for_most_that_none_has() {
        let making = |makes, role| Recipe {
            makes,
            role,
            ..Recipe::default()
        };
        let recipes = [making(70, roles::SCRIBE), making(71, roles::BREWER)];
        let none = BTreeSet::new();
        assert_eq!(
            wanted_role(&none, &recipes, &[(70, 5), (71, 9)]),
            roles::BREWER
        );
        let brewing = BTreeSet::from([roles::BREWER]);
        assert_eq!(
            wanted_role(&brewing, &recipes, &[(70, 5), (71, 9)]),
            roles::SCRIBE
        );
        assert_eq!(
            wanted_role(&none, &recipes, &[]),
            roles::MINER,
            "asked nothing"
        );
        let all: BTreeSet<u32> = (0..20).collect();
        assert_eq!(
            wanted_role(&all, &recipes, &[]),
            roles::MINER,
            "every trade held"
        );
    }
}

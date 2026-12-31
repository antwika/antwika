//! Roles (D-124, D-152): what each dwarf does best, any of the roles at
//! once. Now and then a dwarf looks about it and weighs what the colony
//! asks of each role's hands, its Calling, against the hands that hold
//! it: it takes up a role short of hands, or drops one with more than
//! enough. The manager weighs it far more often, for every dwarf, by
//! how long a job of each role takes as well as how many wait (D-153),
//! and goes to tell the one it picks, which does as it is told; while
//! there is a manager, the others leave it to it. A role held only by
//! the dead passes to the first living miner.

use super::*;

/// Whether `role` passes only to an heir, as the vocabulary lists them:
/// the plan's and the stall's (D-156).
pub fn heirs_only(role: u32) -> bool {
    listed(words::heirs::NAMES, roles::NAMES, role)
}

/// The roles a dwarf may have a knack or a fumble for (D-162): those
/// taken up and dropped as the colony calls, but the manager's, which is
/// no work of the hands.
pub fn talents() -> Vec<u32> {
    (0..u32::try_from(roles::NAMES.len()).unwrap_or(0))
        .filter(|&role| !heirs_only(role) && role != roles::MANAGER)
        .collect()
}

antwika_abi::reads! {
    /// The components `roles` reads.
    pub struct RolesReads {
        dwarf: crate::Mind,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        youth: crate::Youth,
        calling: crate::Calling,
        nature: crate::Nature,
        skill: crate::Skill,
    }
}

antwika_abi::writes! {
    /// The components `roles` writes.
    pub struct RolesWrites {
        role: crate::Role,
    }
}

/// The bit of `role` in a set of roles.
pub fn bit(role: u32) -> u32 {
    1_u32.checked_shl(role).unwrap_or(0)
}

/// Whether the roles `held` include `role`.
pub fn holds(held: u32, role: u32) -> bool {
    held & bit(role) != 0
}

/// The roles `slot` holds, of `column`, the Role column; with none, a
/// miner's.
pub fn held(column: ColumnRef<'_>, slot: u32) -> u32 {
    column
        .get(slot)
        .map_or(bit(roles::MINER), |words| Role::read(words).held)
}

/// How many roles of a set.
pub fn count(held: u32) -> u32 {
    held.count_ones()
}

/// How the roles system weighs, from its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub keep: u32,
    pub most: u32,
    pub asks: Asks,
}

/// How the hands wanted for a role are worked out, from the tuning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asks {
    pub dig_share: u32,
    pub managed_from: u32,
    pub horizon: u32,
    /// Whether it is the manager weighing, which knows how long jobs
    /// take (D-153).
    pub measured: bool,
}

/// How long a job of a role takes, on average, learned from `time`, of
/// `jobs` before, and one that `took` so many ticks (D-153): the first
/// as it was, then each `memory` eighths of the time before against the
/// job just done.
pub fn learned(time: u32, jobs: u32, took: u32, memory: u64) -> u32 {
    if jobs == 0 {
        return took;
    }
    let blended = u64::from(time)
        .saturating_mul(memory)
        .saturating_add(u64::from(took))
        .checked_div(memory.saturating_add(1))
        .unwrap_or(0);
    u32::try_from(blended).unwrap_or(u32::MAX)
}

/// A grown dwarf as the roles system sees it: its roles, the tick it
/// last took one up or dropped one, and the roles it has a knack for and
/// fumbles, `u32::MAX` none (D-162).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    pub slot: u32,
    pub held: u32,
    pub since: u32,
    pub knack: u32,
    pub fumble: u32,
    /// The roles it likes and dislikes the work of, and those it is
    /// practised at, a bit each (D-428).
    pub likes: u32,
    pub dislikes: u32,
    pub practised: u32,
}

impl Hand {
    /// Whether it would rather not do the work of `role`: its fumble, or
    /// work it dislikes (D-428).
    pub fn shuns(&self, role: u32) -> bool {
        role == self.fumble || holds(self.dislikes, role)
    }

    /// Whether it takes to the work of `role`: its knack, or work it likes
    /// (D-428).
    pub fn takes_to(&self, role: u32) -> bool {
        role == self.knack || holds(self.likes, role)
    }
}

/// The roles `skill`, the words of a Skill, has `at` jobs or more of, a
/// bit each (D-428).
pub fn practised_in(skill: Option<&[u32]>, at: u32) -> u32 {
    skill.map_or(0, |skill| {
        skill
            .iter()
            .enumerate()
            .filter(|&(_, &jobs)| jobs >= at.max(1))
            .map(|(role, _)| bit(u32::try_from(role).unwrap_or(u32::MAX)))
            .fold(0, |bits, role| bits | role)
    })
}

/// What the colony asks of a role: the work waiting, the workshops where
/// it is done, and how long a job of it takes, none if not yet known.
pub type Calls = BTreeMap<u32, (u32, u32, u32)>;

/// How many hands the colony wants for `role`, of `hands` grown: a
/// miner for each share of the rock marked, one at least, a woodcutter
/// for each share of the trees to fell, and a mason for each of what
/// there is to build, which is not built at a bench (D-487): held to the
/// benches, a colony of fifty had one mason and forty marks waiting; a
/// manager, in a colony
/// big enough; a trade, a hand for each piece waiting to be made, as
/// many as it has workshops, every one built counted (D-488). None for a role that passes only to an heir. Weighed
/// by the manager, a role whose jobs' time it knows wants as many hands
/// as would see its work waiting done within the horizon (D-153).
pub fn wanted(role: u32, calls: &Calls, hands: u32, weights: Asks) -> u32 {
    let (work, shops, time) = calls.get(&role).copied().unwrap_or((0, 0, 0));
    let timed = (weights.measured && time > 0).then(|| {
        let load = u64::from(work).saturating_mul(u64::from(time));
        u32::try_from(load.div_ceil(u64::from(weights.horizon.max(1)))).unwrap_or(u32::MAX)
    });
    let shared = || timed.unwrap_or_else(|| work.div_ceil(weights.dig_share.max(1)));
    match role {
        roles::MINER => shared().max(1),
        roles::WOODCUTTER | roles::MASON => shared(),
        roles::MANAGER => u32::from(hands >= weights.managed_from),
        _ if heirs_only(role) => 0,
        _ => timed.unwrap_or(work).min(shops),
    }
}

/// Who takes up which healer's trade at once, waiting for no turn and however
/// many it holds (D-571): one that has wounds waiting and that nobody holds.
/// They bleed meanwhile, and each looks about it but every few minutes. The
/// architect, only if it is alone.
pub fn pressed(hands: &[Hand], calls: &Calls) -> Option<(u32, u32)> {
    let healers = [roles::DIAGNOSTICIAN, roles::SUTURER, roles::BONESETTER];
    let waits = |role: &u32| calls.get(role).is_some_and(|call| call.0 > 0);
    let nobody = |role: &u32| !hands.iter().any(|hand| holds(hand.held, *role));
    let role = healers
        .into_iter()
        .find(|role| waits(role) && nobody(role))?;
    let best = hands.iter().max_by_key(|hand| {
        (
            !holds(hand.held, roles::ARCHITECT),
            !hand.shuns(role),
            hand.takes_to(role),
            holds(hand.practised, role),
            std::cmp::Reverse((count(hand.held), hand.slot)),
        )
    })?;
    Some((best.slot, role))
}

/// How many of those who hold `held` hold each role.
pub fn holders(held: &[u32]) -> BTreeMap<u32, u32> {
    let mut holding: BTreeMap<u32, u32> = BTreeMap::new();
    for role in 0..u32::BITS {
        let many = held.iter().filter(|&&of| holds(of, role)).count();
        if many > 0 {
            holding.insert(role, u32::try_from(many).unwrap_or(u32::MAX));
        }
    }
    holding
}

/// How a role stands (D-488): `by`, how far its hands fall short of what
/// the colony wants, above nothing, or how many more it has, below; the
/// `work` waiting for them; and how much of it is `beyond` them, more
/// than a job for each, though they would see it done in time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stand {
    pub by: i64,
    pub work: u32,
    pub beyond: i64,
}

/// How each role the colony asks for stands with `held`, the roles each
/// of its grown dwarves holds; the roles that pass only to an heir left
/// out.
pub fn balance(held: &[u32], calls: &Calls, weights: Asks) -> BTreeMap<u32, Stand> {
    let holding = holders(held);
    let grown = u32::try_from(held.len()).unwrap_or(u32::MAX);
    let roles_asked = calls.keys().chain(holding.keys());
    roles_asked
        .copied()
        .filter(|&role| !heirs_only(role))
        .map(|role| {
            let want = wanted(role, calls, grown, weights);
            let have = i64::from(holding.get(&role).copied().unwrap_or(0));
            let (work, shops, _) = calls.get(&role).copied().unwrap_or((0, 0, 0));
            let room = match role {
                roles::MINER | roles::WOODCUTTER | roles::MASON => work,
                _ => work.min(shops),
            };
            let stand = Stand {
                by: i64::from(want).saturating_sub(have),
                work,
                beyond: i64::from(room).saturating_sub(have),
            };
            (role, stand)
        })
        .collect()
}

/// What `hand` makes of the colony, looking about it at `now`: the role
/// it takes up, the one shortest of hands that it has not, while it
/// holds fewer than the most; or else the one it drops, the one with
/// the most hands to spare that it has held long enough and is not its
/// only one, nor the last miner's. `true` taking up. Its knack it takes
/// up before any other short of hands, and drops last; its fumble it
/// takes up only if no other is short, and drops first (D-162). Holding
/// the most, with a role shorter of hands than one it holds would be
/// were it let go, it lets that one go, held long enough, to take up the
/// other at its next look (D-294). With no role short of hands, one none
/// of whose roles has any work takes up that with the most waiting beyond
/// its hands (D-488): eight cooks with no kitchen stood by while eighty
/// tiles waited to be dug. Of roles to let go, one with no work goes
/// first.
pub fn change(
    hand: Hand,
    hands: &[Hand],
    calls: &Calls,
    now: u32,
    weights: Weights,
) -> Option<(u32, bool)> {
    change_by(hand, &balance_of(hands, calls, weights), now, weights)
}

/// How each role stands with `hands`, as `balance`.
fn balance_of(hands: &[Hand], calls: &Calls, weights: Weights) -> BTreeMap<u32, Stand> {
    let held: Vec<u32> = hands.iter().map(|hand| hand.held).collect();
    balance(&held, calls, weights.asks)
}

/// Whether one who holds `held` stands idle by its trades (D-488): not
/// one of them has work waiting, nor lacks a hand.
fn idle(held: u32, balance: &BTreeMap<u32, Stand>) -> bool {
    (0..u32::BITS)
        .filter(|&role| holds(held, role))
        .all(|role| {
            balance
                .get(&role)
                .is_some_and(|stand| stand.by < 0 && stand.work == 0)
        })
}

/// What `hand` makes of the colony, as `change`, the colony's `balance`
/// worked out once for every hand weighed (D-452): the manager weighing
/// a thousand dwarves counted each role's holders a thousand times.
pub fn change_by(
    hand: Hand,
    balance: &BTreeMap<u32, Stand>,
    now: u32,
    weights: Weights,
) -> Option<(u32, bool)> {
    // The architect takes up no other role, and lets any go (D-426): every
    // mark of the plan waits on its drafting, and a hundred dwarves stood
    // idle while it kept a well.
    if holds(hand.held, roles::ARCHITECT) {
        return (0..u32::try_from(roles::NAMES.len()).unwrap_or(0))
            .find(|&role| role != roles::ARCHITECT && holds(hand.held, role))
            .map(|role| (role, false));
    }
    // Its taste and its practice first (D-428): a role it dislikes last,
    // one it likes or is practised at first, then the colony's want.
    let first_of = |lack: fn(&Stand) -> i64| {
        balance
            .iter()
            .map(|(&role, stand)| (role, lack(stand)))
            .filter(|&(role, by)| by > 0 && !holds(hand.held, role))
            .max_by_key(|&(role, by)| {
                (
                    !hand.shuns(role),
                    hand.takes_to(role),
                    holds(hand.practised, role),
                    by,
                    std::cmp::Reverse(role),
                )
            })
    };
    let short = first_of(|stand| stand.by);
    let full = count(hand.held) >= weights.most;
    let take = short
        .or_else(|| first_of(|stand| stand.beyond).filter(|_| idle(hand.held, balance)))
        .filter(|_| !full)
        .map(|(role, _)| (role, true));
    // Full: the role it holds the colony needs least, if letting it go
    // leaves the colony less short than it is of the one it lacks.
    let swap = || {
        let (_, wanted_by) = short.filter(|_| full)?;
        balance
            .iter()
            .filter(|&(&role, _)| holds(hand.held, role))
            .filter(|_| now.wrapping_sub(hand.since) >= weights.keep)
            .min_by_key(|&(&role, stand)| {
                (
                    !hand.shuns(role),
                    hand.takes_to(role),
                    holds(hand.practised, role),
                    stand.by,
                    role,
                )
            })
            .filter(|&(_, stand)| stand.by.saturating_add(1) < wanted_by)
            .map(|(&role, _)| (role, false))
    };
    let spare = || {
        balance
            .iter()
            .filter(|&(&role, stand)| stand.by < 0 && holds(hand.held, role))
            .filter(|_| count(hand.held) > 1 && now.wrapping_sub(hand.since) >= weights.keep)
            .min_by_key(|&(&role, stand)| {
                (
                    stand.work > 0,
                    !hand.shuns(role),
                    hand.takes_to(role),
                    holds(hand.practised, role),
                    stand.by,
                    role,
                )
            })
            .map(|(&role, _)| (role, false))
    };
    take.or_else(swap).or_else(spare)
}

/// What the manager would have one of `hands` do: of those whose own
/// look about them would change a role, the one taking up a role
/// shortest of hands first, one idle by its trades before others
/// (D-488), then the one dropping a role with most to spare, fewest
/// roles first to take up, most to drop.
pub fn order(
    hands: &[Hand],
    calls: &Calls,
    now: u32,
    weights: Weights,
) -> Option<(u32, u32, bool)> {
    let balance = balance_of(hands, calls, weights);
    let by = |role: u32| balance.get(&role).map_or(0, |stand| stand.by);
    hands
        .iter()
        .filter_map(|&hand| {
            let (role, take) = change_by(hand, &balance, now, weights)?;
            Some((hand, role, take))
        })
        .max_by_key(|&(hand, role, take)| {
            let pressing = if take {
                by(role)
            } else {
                by(role).saturating_neg()
            };
            let roles_held = i64::from(count(hand.held));
            (
                take,
                pressing,
                take && idle(hand.held, &balance),
                if take {
                    roles_held.saturating_neg()
                } else {
                    roles_held
                },
                std::cmp::Reverse(hand.slot),
            )
        })
        .map(|(hand, role, take)| (hand.slot, role, take))
}

/// The dwarf that takes up a role held only by the dead: of `dwarves`,
/// each its roles and whether it lives, in slot order, the first living
/// miner, and the role it takes, the first of the dead's that no living
/// dwarf holds.
pub fn heir(dwarves: &[(u32, u32, bool)]) -> Option<(u32, u32)> {
    let held = |role: u32| {
        dwarves
            .iter()
            .any(|&(_, of, alive)| alive && holds(of, role))
    };
    let orphan = dwarves
        .iter()
        .filter(|&&(_, _, alive)| !alive)
        .flat_map(|&(_, of, _)| (0..u32::BITS).filter(move |&role| holds(of, role)))
        .find(|&role| role != roles::MINER && !held(role))?;
    dwarves
        .iter()
        .find(|&&(_, of, alive)| alive && holds(of, roles::MINER))
        .map(|&(slot, _, _)| (slot, orphan))
}

/// The roles `held`, with `role` taken up or dropped.
pub fn changed(held: u32, role: u32, take: bool) -> u32 {
    if take {
        held | bit(role)
    } else {
        held & !bit(role)
    }
}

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
fn heirs_only(role: u32) -> bool {
    listed(words::heirs::NAMES, roles::NAMES, role)
}

/// The roles a dwarf may have a knack or a fumble for (D-162): those
/// taken up and dropped as the colony calls, but the manager's, which is
/// no work of the hands.
pub(crate) fn talents() -> Vec<u32> {
    (0..u32::try_from(roles::NAMES.len()).unwrap_or(0))
        .filter(|&role| !heirs_only(role) && role != roles::MANAGER)
        .collect()
}

/// The roles kernel. Settings, each defaulting to the constant of its
/// name: `observe`, `manage`, `keep`, `most`, `dig_share`,
/// `managed_from` and `horizon`.
pub struct Roles;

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
pub(crate) fn bit(role: u32) -> u32 {
    1_u32.checked_shl(role).unwrap_or(0)
}

/// Whether the roles `held` include `role`.
pub(crate) fn holds(held: u32, role: u32) -> bool {
    held & bit(role) != 0
}

/// The roles `slot` holds, of `column`, the Role column; with none, a
/// miner's.
pub(crate) fn held(column: ColumnRef<'_>, slot: u32) -> u32 {
    column
        .get(slot)
        .map_or(bit(roles::MINER), |words| Role::read(words).held)
}

/// How many roles of a set.
fn count(held: u32) -> u32 {
    held.count_ones()
}

/// How the roles system weighs, from its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weights {
    pub(crate) keep: u32,
    pub(crate) most: u32,
    pub(crate) dig_share: u32,
    pub(crate) managed_from: u32,
    pub(crate) horizon: u32,
    /// Whether it is the manager weighing, which knows how long jobs
    /// take (D-153).
    pub(crate) measured: bool,
}

/// How long a job of a role takes, on average, learned from `time`, of
/// `jobs` before, and one that `took` so many ticks (D-153): the first
/// as it was, then each `memory` eighths of the time before against the
/// job just done.
pub(crate) fn learned(time: u32, jobs: u32, took: u32, memory: u64) -> u32 {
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
pub(crate) struct Hand {
    pub(crate) slot: u32,
    pub(crate) held: u32,
    pub(crate) since: u32,
    pub(crate) knack: u32,
    pub(crate) fumble: u32,
    /// The roles it likes and dislikes the work of, and those it is
    /// practised at, a bit each (D-428).
    pub(crate) likes: u32,
    pub(crate) dislikes: u32,
    pub(crate) practised: u32,
}

impl Hand {
    /// Whether it would rather not do the work of `role`: its fumble, or
    /// work it dislikes (D-428).
    pub(crate) fn shuns(&self, role: u32) -> bool {
        role == self.fumble || holds(self.dislikes, role)
    }

    /// Whether it takes to the work of `role`: its knack, or work it likes
    /// (D-428).
    pub(crate) fn takes_to(&self, role: u32) -> bool {
        role == self.knack || holds(self.likes, role)
    }
}

/// The roles `skill`, the words of a Skill, has `at` jobs or more of, a
/// bit each (D-428).
pub(crate) fn practised_in(skill: Option<&[u32]>, at: u32) -> u32 {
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
pub(crate) type Calls = BTreeMap<u32, (u32, u32, u32)>;

/// How many hands the colony wants for `role`, of `hands` grown: a
/// miner for each share of the rock marked, one at least, and a
/// woodcutter for each share of the trees to fell; a manager, in a colony
/// big enough; a trade, a hand for each recipe waiting, as many as it
/// has workshops. None for a role that passes only to an heir. Weighed
/// by the manager, a role whose jobs' time it knows wants as many hands
/// as would see its work waiting done within the horizon (D-153).
pub(crate) fn wanted(role: u32, calls: &Calls, hands: u32, weights: Weights) -> u32 {
    let (work, shops, time) = calls.get(&role).copied().unwrap_or((0, 0, 0));
    let timed = (weights.measured && time > 0).then(|| {
        let load = u64::from(work).saturating_mul(u64::from(time));
        u32::try_from(load.div_ceil(u64::from(weights.horizon.max(1)))).unwrap_or(u32::MAX)
    });
    let shared = || timed.unwrap_or_else(|| work.div_ceil(weights.dig_share.max(1)));
    match role {
        roles::MINER => shared().max(1),
        roles::WOODCUTTER => shared(),
        roles::MANAGER => u32::from(hands >= weights.managed_from),
        _ if heirs_only(role) => 0,
        _ => timed.unwrap_or(work).min(shops),
    }
}

/// How many of `hands` hold each role.
fn holders(hands: &[Hand]) -> BTreeMap<u32, u32> {
    let mut holding: BTreeMap<u32, u32> = BTreeMap::new();
    for role in 0..u32::BITS {
        let many = hands.iter().filter(|hand| holds(hand.held, role)).count();
        if many > 0 {
            holding.insert(role, u32::try_from(many).unwrap_or(u32::MAX));
        }
    }
    holding
}

/// Of each role the colony asks for, how far its hands fall short of
/// what it wants, above nothing, or how many more it has, below; the
/// roles that pass only to an heir left out.
fn balance(hands: &[Hand], calls: &Calls, weights: Weights) -> BTreeMap<u32, i64> {
    let holding = holders(hands);
    let grown = u32::try_from(hands.len()).unwrap_or(u32::MAX);
    let roles_asked = calls.keys().chain(holding.keys());
    roles_asked
        .copied()
        .filter(|&role| !heirs_only(role))
        .map(|role| {
            let want = wanted(role, calls, grown, weights);
            let have = holding.get(&role).copied().unwrap_or(0);
            (role, i64::from(want).saturating_sub(i64::from(have)))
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
/// other at its next look (D-294).
pub(crate) fn change(
    hand: Hand,
    hands: &[Hand],
    calls: &Calls,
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
    let balance = balance(hands, calls, weights);
    // Its taste and its practice first (D-428): a role it dislikes last,
    // one it likes or is practised at first, then the colony's want.
    let short = balance
        .iter()
        .filter(|&(&role, &by)| by > 0 && !holds(hand.held, role))
        .max_by_key(|&(&role, &by)| {
            (
                !hand.shuns(role),
                hand.takes_to(role),
                holds(hand.practised, role),
                by,
                std::cmp::Reverse(role),
            )
        })
        .map(|(&role, &by)| (role, by));
    let full = count(hand.held) >= weights.most;
    let take = short.filter(|_| !full).map(|(role, _)| (role, true));
    // Full: the role it holds the colony needs least, if letting it go
    // leaves the colony less short than it is of the one it lacks.
    let swap = || {
        let (_, wanted_by) = short.filter(|_| full)?;
        balance
            .iter()
            .filter(|&(&role, _)| holds(hand.held, role))
            .filter(|_| now.wrapping_sub(hand.since) >= weights.keep)
            .min_by_key(|&(&role, &by)| {
                (
                    !hand.shuns(role),
                    hand.takes_to(role),
                    holds(hand.practised, role),
                    by,
                    role,
                )
            })
            .filter(|&(_, &by)| by.saturating_add(1) < wanted_by)
            .map(|(&role, _)| (role, false))
    };
    let spare = || {
        balance
            .iter()
            .filter(|&(&role, &by)| by < 0 && holds(hand.held, role))
            .filter(|_| count(hand.held) > 1 && now.wrapping_sub(hand.since) >= weights.keep)
            .min_by_key(|&(&role, &by)| {
                (
                    !hand.shuns(role),
                    hand.takes_to(role),
                    holds(hand.practised, role),
                    by,
                    role,
                )
            })
            .map(|(&role, _)| (role, false))
    };
    take.or_else(swap).or_else(spare)
}

/// What the manager would have one of `hands` do: of those whose own
/// look about them would change a role, the one taking up a role
/// shortest of hands first, then the one dropping a role with most to
/// spare, fewest roles first to take up, most to drop.
pub(crate) fn order(
    hands: &[Hand],
    calls: &Calls,
    now: u32,
    weights: Weights,
) -> Option<(u32, u32, bool)> {
    let balance = balance(hands, calls, weights);
    let by = |role: u32| balance.get(&role).copied().unwrap_or(0);
    hands
        .iter()
        .filter_map(|&hand| {
            let (role, take) = change(hand, hands, calls, now, weights)?;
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
pub(crate) fn heir(dwarves: &[(u32, u32, bool)]) -> Option<(u32, u32)> {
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
fn changed(held: u32, role: u32, take: bool) -> u32 {
    if take {
        held | bit(role)
    } else {
        held & !bit(role)
    }
}

impl CpuKernel for Roles {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = RolesReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let (observe, manage) = (
            tuned::<u32>(kernel, "observe")?.max(1),
            tuned::<u32>(kernel, "manage")?.max(1),
        );
        // The jobs of a role that make a dwarf practised at it (D-428).
        let practised_at: u32 = tuned(kernel, "practised_at")?;
        let mut weights = Weights {
            keep: tuned(kernel, "keep")?,
            most: tuned(kernel, "most")?,
            dig_share: tuned(kernel, "dig_share")?,
            managed_from: tuned(kernel, "managed_from")?,
            horizon: tuned(kernel, "horizon")?,
            measured: false,
        };
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let calls: Calls = entries(reading.calling)
            .map(|(_, words)| Calling::read(words))
            .map(|calling| (calling.role, (calling.work, calling.shops, calling.time)))
            .collect();
        let Some(RolesWrites {
            role: roles_out, ..
        }) = RolesWrites::of(kernel)
        else {
            return Err(1);
        };
        let dwarves: Vec<(u32, Role, bool)> = roles_out
            .entries()
            .filter(|(slot, _)| reading.dwarf.get(*slot).is_some())
            .map(|(slot, words)| (slot, Role::read(words), living.lives(slot)))
            .collect();
        // A role held only by the dead, to the first living miner.
        let lives: Vec<(u32, u32, bool)> = dwarves
            .iter()
            .map(|&(slot, role, alive)| (slot, role.held, alive))
            .collect();
        if let Some((slot, orphan)) = heir(&lives) {
            value_mut(roles_out, slot).into_iter().for_each(|words| {
                let mut role = Role::read(words);
                (role.held, role.since) = (changed(role.held, orphan, true), now);
                role.write(words);
            });
            return Ok(());
        }
        // Only the grown and living weigh the colony's calls, and only if
        // it has any (D-152).
        if calls.is_empty() {
            return Ok(());
        }
        let mut roles_now: BTreeMap<u32, Role> = dwarves
            .iter()
            .filter(|&&(slot, _, alive)| alive && reading.youth.get(slot).is_none())
            .map(|&(slot, role, _)| (slot, role))
            .collect();
        // What a dwarf's nature has it take to and shy from (D-162).
        let talents_of = |slot: u32| {
            let nature = reading.nature.get(slot).map(Nature::read);
            Hand {
                slot,
                held: 0,
                since: 0,
                knack: nature.map_or(u32::MAX, |nature| nature.knack),
                fumble: nature.map_or(u32::MAX, |nature| nature.fumble),
                likes: nature.map_or(0, |nature| nature.likes),
                dislikes: nature.map_or(0, |nature| nature.dislikes),
                practised: practised_in(reading.skill.get(slot), practised_at),
            }
        };
        let hands = |roles_now: &BTreeMap<u32, Role>| -> Vec<Hand> {
            roles_now
                .iter()
                .map(|(&slot, role)| Hand {
                    slot,
                    held: role.held,
                    since: role.since,
                    ..talents_of(slot)
                })
                .collect()
        };
        let mut wrote: BTreeSet<u32> = BTreeSet::new();
        let entity_of = |slot: u32| entity(generations, slot);
        // The manager: its order carried out once it stands beside the
        // one it tells; one no longer wanted, or whose dwarf is gone,
        // forgotten; and, on its turn, a new one.
        let manager = roles_now
            .iter()
            .find(|(_, role)| holds(role.held, roles::MANAGER))
            .map(|(&slot, &role)| (slot, role));
        if let Some((boss, before)) = manager {
            // The manager knows how long jobs take (D-153).
            weights.measured = true;
            let mut charge = before;
            let telling = reading
                .dwarf
                .get(boss)
                .map(Mind::read)
                .is_some_and(|dwarf| {
                    dwarf.task == DIRECT && dwarf.working && dwarf.aid == charge.whom
                });
            let take = charge.order > 0;
            let role = charge.order.unsigned_abs().saturating_sub(1);
            let told = roles_now
                .get(&charge.whom.slot)
                .copied()
                .filter(|_| charge.order != 0 && entity_of(charge.whom.slot) == charge.whom);
            let wanted_still = told.is_some_and(|told| {
                let hand = Hand {
                    slot: charge.whom.slot,
                    held: told.held,
                    since: told.since,
                    ..talents_of(charge.whom.slot)
                };
                change(hand, &hands(&roles_now), &calls, now, weights) == Some((role, take))
            });
            if let Some(told) = told.filter(|_| wanted_still && telling) {
                let done = Role {
                    held: changed(told.held, role, take),
                    since: now,
                    ..told
                };
                roles_now.insert(charge.whom.slot, done);
                wrote.insert(charge.whom.slot);
            }
            if charge.order != 0 && !(wanted_still && !telling) {
                charge.whom = Entity::NONE;
                charge.order = 0;
            }
            let turn = boss.wrapping_add(now).checked_rem(manage) == Some(0);
            if let Some((whom, role, take)) = order(&hands(&roles_now), &calls, now, weights)
                .filter(|_| charge.order == 0 && turn)
            {
                if whom == boss {
                    // Its own roles it changes where it stands.
                    charge.held = changed(charge.held, role, take);
                    charge.since = now;
                } else {
                    let told = i32::try_from(role.saturating_add(1)).unwrap_or(i32::MAX);
                    charge.whom = entity_of(whom);
                    charge.order = if take { told } else { told.saturating_neg() };
                }
            }
            if charge != before {
                roles_now.insert(boss, charge);
                wrote.insert(boss);
            }
        }
        // Each grown dwarf, on its turn, looks about it, unless there is a
        // manager to see to it (D-153).
        let turns: Vec<(u32, Role)> = roles_now
            .iter()
            .filter(|_| manager.is_none())
            .filter(|&(&slot, _)| slot.wrapping_add(now).checked_rem(observe) == Some(0))
            .map(|(&slot, &role)| (slot, role))
            .collect();
        for (slot, role) in turns {
            let hand = Hand {
                slot,
                held: role.held,
                since: role.since,
                ..talents_of(slot)
            };
            if let Some((of, take)) = change(hand, &hands(&roles_now), &calls, now, weights) {
                let done = Role {
                    held: changed(role.held, of, take),
                    since: now,
                    ..role
                };
                roles_now.insert(slot, done);
                wrote.insert(slot);
            }
        }
        for (&slot, role) in roles_now.iter().filter(|(slot, _)| wrote.contains(slot)) {
            value_mut(roles_out, slot)
                .into_iter()
                .for_each(|words| role.write(words));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::as_conversions, clippy::arithmetic_side_effects)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, run_system};
    use common_components::hold::PART;

    /// The roles of each dwarf after the roles system runs once, at tick
    /// 0, over `dwarves`, each its slot, roles and the tick it last
    /// changed them, whether it lives, and what the colony asks of each
    /// role, `calls`.
    fn run_roles(dwarves: &[(u32, u32, u32, bool)], calls: &[(u32, u32, u32)]) -> Vec<u32> {
        let system = load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "roles")
            .unwrap();
        let rows = |words: Vec<Vec<u32>>| -> Vec<(u32, Vec<u32>)> {
            dwarves.iter().map(|d| d.0).zip(words).collect()
        };
        let dwarf_rows = rows(dwarves.iter().map(|_| Mind::default().to_words()).collect());
        // Each dwarf's heart, at its slot and 100 on, broken if it is dead.
        let hearts: Vec<(u32, Vec<u32>, Vec<u32>)> = dwarves
            .iter()
            .map(|&(slot, _, _, alive)| {
                let part = Attached {
                    to: Entity::new(slot, 0),
                    how: PART,
                };
                let health = Health {
                    amount: u32::from(alive) * 50,
                    most: 50,
                };
                (slot + 100, part.to_words(), health.to_words())
            })
            .collect();
        let callings: Vec<(u32, Vec<u32>)> = calls
            .iter()
            .enumerate()
            .map(|(at, &(role, work, shops))| {
                (
                    at as u32 + 200,
                    Calling {
                        role,
                        work,
                        shops,
                        ..Calling::default()
                    }
                    .to_words(),
                )
            })
            .collect();
        let as_column = |words: u32, rows: &[(u32, Vec<u32>)]| {
            let borrowed: Vec<(u32, &[u32])> = rows
                .iter()
                .map(|(slot, value)| (*slot, value.as_slice()))
                .collect();
            column(words, &borrowed)
        };
        let parts: Vec<(u32, Vec<u32>)> = hearts.iter().map(|h| (h.0, h.1.clone())).collect();
        let healths: Vec<(u32, Vec<u32>)> = hearts.iter().map(|h| (h.0, h.2.clone())).collect();
        let vitals: Vec<(u32, Vec<u32>)> = hearts.iter().map(|h| (h.0, Vec::new())).collect();
        let reads = [
            as_column(Mind::WORDS as u32, &dwarf_rows),
            as_column(Attached::WORDS as u32, &parts),
            as_column(Health::WORDS as u32, &healths),
            as_column(0, &vitals),
            column(0, &[]),
            as_column(Calling::WORDS as u32, &callings),
        ];
        let roles_in = rows(
            dwarves
                .iter()
                .map(|&(_, held, since, _)| {
                    Role {
                        held,
                        since,
                        whom: Entity::NONE,
                        order: 0,
                    }
                    .to_words()
                })
                .collect(),
        );
        let mut writes = [as_column(Role::WORDS as u32, &roles_in)];
        run_system(
            system.as_ref(),
            &reads,
            &mut writes,
            4000,
            &crate::tuning::given::config("roles"),
        )
        .unwrap();
        dwarves
            .iter()
            .map(|d| Role::read(writes[0].get(d.0).unwrap()).held)
            .collect()
    }

    #[test]
    fn the_roles_system_gives_a_role_held_only_by_the_dead_to_a_living_miner() {
        // Dwarf 1, a cook, is dead; dwarf 2, a miner, takes up cooking too.
        let (cook, miner) = (bit(roles::COOK), bit(roles::MINER));
        let after = run_roles(&[(1, cook, 0, false), (2, miner, 0, true)], &[]);
        assert_eq!(after, vec![cook, miner | cook]);
    }

    #[test]
    fn the_roles_system_has_a_manager_change_its_own_roles_where_it_stands() {
        // The manager, at slot 0, its turn at tick 0, the only one: the
        // smith's work wants a hand, and it takes it up itself.
        let manager = bit(roles::MINER) | bit(roles::MANAGER);
        let after = run_roles(&[(0, manager, 0, true)], &[(roles::SMITH, 1, 1)]);
        assert_eq!(after, vec![manager | bit(roles::SMITH)]);
    }

    #[test]
    fn the_roles_system_has_a_dwarf_on_its_turn_drop_a_role_long_held_and_unwanted() {
        // At slot 3600, its turn at tick 0, a miner and cook long since,
        // with nothing to cook.
        let both = bit(roles::MINER) | bit(roles::COOK);
        let after = run_roles(
            &[(3600, both, u32::MAX - 5000, true)],
            &[(roles::MINER, 1, 0)],
        );
        assert_eq!(after, vec![bit(roles::MINER)]);
    }

    #[test]
    fn the_roles_system_leaves_a_dwarf_on_its_turn_as_it_is_with_nothing_to_change() {
        // At slot 3600, its turn at tick 0, a miner only, and the colony
        // asks for one miner: it keeps its role.
        let after = run_roles(
            &[(3600, bit(roles::MINER), 0, true)],
            &[(roles::MINER, 1, 0)],
        );
        assert_eq!(after, vec![bit(roles::MINER)]);
    }

    const W: Weights = Weights {
        keep: 100,
        most: 3,
        dig_share: 6,
        managed_from: 6,
        horizon: 600,
        measured: false,
    };

    fn hand(slot: u32, roles_held: &[u32], since: u32) -> Hand {
        Hand {
            slot,
            held: roles_held.iter().fold(0, |held, &role| held | bit(role)),
            since,
            knack: u32::MAX,
            fumble: u32::MAX,
            likes: 0,
            dislikes: 0,
            practised: 0,
        }
    }

    #[test]
    fn the_architect_takes_up_no_other_role_and_lets_one_go() {
        // D-426.
        let calls = Calls::from([(roles::KEEPER, (5, 1, 0))]);
        let architect = hand(1, &[roles::ARCHITECT], 0);
        assert_eq!(change(architect, &[architect], &calls, 0, W), None);
        let keeping = hand(1, &[roles::ARCHITECT, roles::KEEPER], 0);
        assert_eq!(
            change(keeping, &[keeping], &calls, 0, W),
            Some((roles::KEEPER, false))
        );
    }

    #[test]
    fn a_dwarf_takes_up_work_it_likes_or_is_practised_at_first_and_what_it_dislikes_last() {
        // D-428: a cook and a smith short of hands alike; the dwarf likes
        // cooking: the cook's; dislikes it: the smith's; practised at
        // smithing, the smith's; and drops what it dislikes first.
        let calls = Calls::from([(roles::SMITH, (1, 1, 0)), (roles::COOK, (1, 1, 0))]);
        let plain = hand(1, &[roles::MINER], 0);
        let hands = [plain, hand(2, &[roles::MINER], 0)];
        let likes = Hand {
            likes: bit(roles::COOK),
            ..plain
        };
        assert_eq!(
            change(likes, &hands, &calls, 0, W),
            Some((roles::COOK, true))
        );
        let dislikes = Hand {
            dislikes: bit(roles::COOK),
            ..plain
        };
        assert_eq!(
            change(dislikes, &hands, &calls, 0, W),
            Some((roles::SMITH, true))
        );
        let practised = Hand {
            practised: bit(roles::SMITH),
            ..plain
        };
        assert_eq!(
            change(practised, &hands, &calls, 0, W),
            Some((roles::SMITH, true))
        );
        assert_eq!(practised_in(Some(&[25, 3, 40]), 20), bit(0) | bit(2));
        assert_eq!(practised_in(None, 20), 0);
    }

    #[test]
    fn a_dwarf_takes_up_the_trade_shortest_of_hands() {
        // Two recipes wait at the one smelter, and nobody smiths; one at the
        // hearth, and nobody cooks.
        let calls = Calls::from([(roles::SMITH, (2, 1, 0)), (roles::COOK, (1, 1, 0))]);
        let hands = [hand(1, &[roles::MINER], 0), hand(2, &[roles::MINER], 0)];
        assert_eq!(
            change(hands[0], &hands, &calls, 0, W),
            Some((roles::SMITH, true))
        );
        // A smith already: the cook's.
        let smith = [hand(1, &[roles::MINER, roles::SMITH], 0), hands[1]];
        assert_eq!(
            change(smith[1], &smith, &calls, 0, W),
            Some((roles::COOK, true))
        );
    }

    #[test]
    fn a_dwarf_takes_up_its_knack_first_and_its_fumble_last() {
        // The smith's is the shortest of hands, as before.
        let calls = Calls::from([(roles::SMITH, (2, 1, 0)), (roles::COOK, (1, 1, 0))]);
        let plain = hand(1, &[roles::MINER], 0);
        let cook_born = Hand {
            knack: roles::COOK,
            ..plain
        };
        assert_eq!(
            change(cook_born, &[cook_born], &calls, 0, W),
            Some((roles::COOK, true))
        );
        let fumbles_smithing = Hand {
            fumble: roles::SMITH,
            ..plain
        };
        assert_eq!(
            change(fumbles_smithing, &[fumbles_smithing], &calls, 0, W),
            Some((roles::COOK, true))
        );
        // Its fumble, when nothing else is short.
        let smiths_only = Calls::from([(roles::SMITH, (2, 1, 0))]);
        assert_eq!(
            change(fumbles_smithing, &[fumbles_smithing], &smiths_only, 0, W),
            Some((roles::SMITH, true))
        );
    }

    #[test]
    fn a_dwarf_drops_its_fumble_first_and_its_knack_last() {
        // Neither the cook's nor the mason's work waits: of the two it
        // would drop the mason's, as before.
        let calls = Calls::from([(roles::SMITH, (1, 1, 0))]);
        let full = hand(1, &[roles::MINER, roles::COOK, roles::MASON], 0);
        let mason_born = Hand {
            knack: roles::MASON,
            ..full
        };
        assert_eq!(
            change(mason_born, &[mason_born], &calls, 500, W),
            Some((roles::COOK, false))
        );
        let fumbles_cooking = Hand {
            fumble: roles::COOK,
            ..full
        };
        assert_eq!(
            change(fumbles_cooking, &[fumbles_cooking], &calls, 500, W),
            Some((roles::COOK, false))
        );
    }

    #[test]
    fn a_dwarf_with_no_room_lets_a_role_go_for_one_shorter_of_hands() {
        // D-294: a smith, cook and mason, each trade's one hand wanted,
        // and two miners wanted, none holding it: it lets one go, the
        // first, to take up mining at its next look. One miner wanted
        // only: as short as the trade it would leave, it keeps its roles.
        let trades = |dig: u32| {
            Calls::from([
                (roles::MINER, (dig, 0, 0)),
                (roles::SMITH, (1, 1, 0)),
                (roles::COOK, (1, 1, 0)),
                (roles::MASON, (1, 1, 0)),
            ])
        };
        let full = hand(1, &[roles::SMITH, roles::COOK, roles::MASON], 0);
        assert_eq!(
            change(full, &[full], &trades(12), 5000, W),
            Some((roles::MASON, false))
        );
        assert_eq!(change(full, &[full], &trades(6), 5000, W), None);
        // Not before it has held them long enough.
        assert_eq!(change(full, &[full], &trades(12), 10, W), None);
    }

    #[test]
    fn a_dwarf_holds_no_more_than_the_most_roles() {
        let calls = Calls::from([(roles::SMITH, (1, 1, 0))]);
        let full = [hand(1, &[roles::MINER, roles::COOK, roles::MASON], 0)];
        // Its cook's and mason's work is done: it drops one, long held,
        // the first of the two.
        assert_eq!(
            change(full[0], &full, &calls, 500, W),
            Some((roles::MASON, false))
        );
        // Not yet long enough.
        assert_eq!(change(full[0], &full, &calls, 50, W), None);
    }

    #[test]
    fn a_crowded_trade_is_dropped_but_never_a_dwarfs_only_role_nor_the_last_miner() {
        let calls = Calls::from([(roles::MINER, (12, 0, 0)), (roles::COOK, (1, 1, 0))]);
        let hands = [
            hand(1, &[roles::MINER, roles::COOK], 0),
            hand(2, &[roles::COOK], 0),
            hand(3, &[roles::MINER], 0),
        ];
        // One cook more than the hearth wants: the first drops it.
        assert_eq!(
            change(hands[0], &hands, &calls, 200, W),
            Some((roles::COOK, false))
        );
        // The second only cooks.
        assert_eq!(change(hands[1], &hands, &calls, 200, W), None);
        // Two miners for one wanted: the one that writes besides drops
        // mining, the first of its roles with hands to spare; the other
        // keeps its only one. Alone, the last miner keeps mining.
        let miners = [
            hand(1, &[roles::MINER, roles::SCRIBE], 0),
            hand(3, &[roles::MINER], 0),
        ];
        let digging = Calls::from([(roles::MINER, (3, 0, 0))]);
        assert_eq!(
            change(miners[0], &miners, &digging, 200, W),
            Some((roles::MINER, false))
        );
        assert_eq!(change(miners[1], &miners, &digging, 200, W), None);
        let last = [hand(1, &[roles::MINER, roles::SCRIBE], 0)];
        assert_eq!(
            change(last[0], &last, &digging, 200, W),
            Some((roles::SCRIBE, false))
        );
    }

    #[test]
    fn a_colony_big_enough_wants_a_manager_and_never_asks_for_an_architect() {
        let calls = Calls::from([(roles::ARCHITECT, (5, 1, 0))]);
        assert_eq!(wanted(roles::MANAGER, &calls, 5, W), 0);
        assert_eq!(wanted(roles::MANAGER, &calls, 6, W), 1);
        assert_eq!(wanted(roles::ARCHITECT, &calls, 6, W), 0);
        assert_eq!(wanted(roles::MINER, &calls, 6, W), 1);
        assert_eq!(
            wanted(roles::MINER, &Calls::from([(0, (13, 0, 0))]), 6, W),
            3
        );
    }

    #[test]
    fn the_time_a_job_takes_is_learned_an_eighth_of_the_way_at_a_time() {
        assert_eq!(learned(0, 0, 400, 7), 400);
        assert_eq!(learned(400, 1, 1200, 7), 500);
        assert_eq!(learned(u32::MAX, 9, u32::MAX, 7), u32::MAX);
    }

    #[test]
    fn the_manager_wants_the_hands_that_would_do_the_work_waiting_within_the_horizon() {
        // Twelve tiles marked, each taking 150 ticks to dig, and two trees
        // to fell, 900 ticks each; three recipes at two workshops, 100
        // ticks each.
        let calls = Calls::from([
            (roles::MINER, (12, 0, 150)),
            (roles::WOODCUTTER, (2, 0, 900)),
            (roles::SMITH, (3, 2, 100)),
            (roles::COOK, (2, 1, 0)),
        ]);
        // A dwarf looking about it counts the work: two miners, one
        // woodcutter, two smiths, one cook.
        let counted: Vec<u32> = [roles::MINER, roles::WOODCUTTER, roles::SMITH, roles::COOK]
            .map(|role| wanted(role, &calls, 6, W))
            .to_vec();
        assert_eq!(counted, vec![2, 1, 2, 1]);
        // The manager weighs it by time too: three miners, three
        // woodcutters, one smith; the cook's time it does not know yet.
        let manager = Weights {
            measured: true,
            ..W
        };
        let timed: Vec<u32> = [roles::MINER, roles::WOODCUTTER, roles::SMITH, roles::COOK]
            .map(|role| wanted(role, &calls, 6, manager))
            .to_vec();
        assert_eq!(timed, vec![3, 3, 1, 1]);
    }

    #[test]
    fn the_manager_has_the_dwarf_with_fewest_roles_take_up_the_trade_most_wanted() {
        let calls = Calls::from([(roles::SMITH, (2, 2, 0)), (roles::COOK, (1, 1, 0))]);
        let hands = [
            hand(1, &[roles::MINER, roles::MASON], 0),
            hand(2, &[roles::MINER], 0),
            hand(3, &[roles::COOK], 0),
        ];
        assert_eq!(order(&hands, &calls, 0, W), Some((2, roles::SMITH, true)));
        // Nothing short: the dwarf with the most roles drops a spare one.
        let quiet = Calls::from([(roles::MINER, (12, 0, 0))]);
        assert_eq!(
            order(&hands, &quiet, 200, W),
            Some((1, roles::MASON, false))
        );
    }

    #[test]
    fn a_role_held_only_by_the_dead_passes_to_the_first_living_miner() {
        let cook = bit(roles::COOK);
        let miner = bit(roles::MINER);
        let dwarves = [(1, cook, false), (2, miner, true), (3, miner, true)];
        assert_eq!(heir(&dwarves), Some((2, roles::COOK)));
        // Another living cook: the role is held.
        let cooks = [(1, cook, false), (2, miner, true), (4, cook | miner, true)];
        assert_eq!(heir(&cooks), None);
        // A dead miner leaves no role, and nobody living takes none.
        assert_eq!(heir(&[(1, miner, false), (2, miner, true)]), None);
        assert_eq!(
            heir(&[(1, cook, false), (2, bit(roles::MASON), true)]),
            None
        );
        // Holding no Role, a dwarf mines.
        let none = antwika_test_kit::column(Role::WORDS as u32, &[]);
        assert_eq!(held(none.view(), 7), miner);
    }
}

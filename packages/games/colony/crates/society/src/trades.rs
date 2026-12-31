//! The `trades` system.

use colony_core::trades::{
    Asks, Calls, Hand, RolesReads, RolesWrites, Weights, change, changed, heir, holds, order,
    practised_in, pressed,
};
#[allow(unused_imports)]
use colony_core::*;

/// The roles kernel. Settings, each defaulting to the constant of its
/// name: `observe`, `manage`, `keep`, `most`, `dig_share`,
/// `managed_from` and `horizon`.
pub struct Roles;

impl CpuKernel for Roles {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = RolesReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (observe, manage) = (
            tuned::<u32>(kernel, "observe")?.max(1),
            tuned::<u32>(kernel, "manage")?.max(1),
        );
        // The jobs of a role that make a dwarf practised at it (D-428).
        let practised_at: u32 = tuned(kernel, "practised_at")?;
        let mut weights = Weights {
            keep: tuned(kernel, "keep")?,
            most: tuned(kernel, "most")?,
            asks: Asks {
                dig_share: tuned(kernel, "dig_share")?,
                managed_from: tuned(kernel, "managed_from")?,
                horizon: tuned(kernel, "horizon")?,
                measured: false,
            },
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
        // A wound with nobody to see to it waits for no turn (D-571).
        if let Some((slot, role)) = pressed(&hands(&roles_now), &calls)
            && let Some(called) = roles_now.get_mut(&slot)
        {
            (called.held, called.since) = (changed(called.held, role, true), now);
            wrote.insert(slot);
        }
        // The manager: its order carried out once it stands beside the
        // one it tells; one no longer wanted, or whose dwarf is gone,
        // forgotten; and, on its turn, a new one.
        let manager = roles_now
            .iter()
            .find(|(_, role)| holds(role.held, roles::MANAGER))
            .map(|(&slot, &role)| (slot, role));
        if let Some((boss, before)) = manager {
            // The manager knows how long jobs take (D-153).
            weights.asks.measured = true;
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
    #[allow(unused_imports)]
    use colony_core::trades::*;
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
            &colony_core::tuning::given::config("roles"),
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

    #[test]
    fn a_wound_nobody_can_see_to_is_answered_at_once_by_the_one_best_fit() {
        // D-571: out of turn, and however many roles it holds; by nobody more
        // while one does. The architect only if it is alone.
        let waiting = [(roles::DIAGNOSTICIAN, 0, 0), (roles::SUTURER, 2, 2)];
        let (miner, sews) = (bit(roles::MINER), bit(roles::SUTURER));
        let architect = bit(roles::ARCHITECT);
        let all = [
            (1, architect, 0, true),
            (2, miner | 2, 0, true),
            (3, miner, 0, true),
        ];
        let after = run_roles(&all, &waiting);
        assert_eq!(after, vec![architect, miner | 2, miner | sews]);
        let again: Vec<_> = all
            .iter()
            .zip(after)
            .map(|(it, held)| (it.0, held, 0, true))
            .collect();
        assert_eq!(
            run_roles(&again, &waiting),
            again.iter().map(|it| it.1).collect::<Vec<_>>()
        );
        assert_eq!(run_roles(&all[..1], &waiting), vec![architect | sews]);
    }

    const W: Weights = Weights {
        keep: 100,
        most: 3,
        asks: Asks {
            dig_share: 6,
            managed_from: 6,
            horizon: 600,
            measured: false,
        },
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
        let writing = Calls::from([(roles::MINER, (3, 0, 0)), (roles::SCRIBE, (1, 1, 0))]);
        assert_eq!(
            change(miners[0], &miners, &writing, 200, W),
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
    fn a_dwarf_whose_trades_have_no_work_takes_up_what_waits_beyond_its_hands() {
        // D-488: three cooks and no kitchen; two miners see the rock
        // marked dug in time, yet ten tiles wait past them.
        let calls = Calls::from([(roles::MINER, (12, 0, 0)), (roles::SMITH, (9, 1, 0))]);
        let mut hands = vec![
            hand(1, &[roles::COOK], 0),
            hand(2, &[roles::MINER], 0),
            hand(3, &[roles::MINER], 0),
            hand(4, &[roles::SMITH], 0),
        ];
        assert_eq!(
            change(hands[0], &hands, &calls, 200, W),
            Some((roles::MINER, true))
        );
        // One with work keeps to it; nor is a second smith taken on for
        // the one anvil.
        assert_eq!(change(hands[3], &hands, &calls, 200, W), None);
        assert_eq!(order(&hands, &calls, 200, W), Some((1, roles::MINER, true)));
        // Then it is the cooking, with no work, that it lets go, though
        // there are more miners to spare.
        hands[0] = hand(1, &[roles::COOK, roles::MINER], 0);
        assert_eq!(
            change(hands[0], &hands, &calls, 200, W),
            Some((roles::COOK, false))
        );
    }

    #[test]
    fn a_colony_big_enough_wants_a_manager_and_never_asks_for_an_architect() {
        let calls = Calls::from([(roles::ARCHITECT, (5, 1, 0))]);
        assert_eq!(wanted(roles::MANAGER, &calls, 5, W.asks), 0);
        assert_eq!(wanted(roles::MANAGER, &calls, 6, W.asks), 1);
        assert_eq!(wanted(roles::ARCHITECT, &calls, 6, W.asks), 0);
        // Masons by what waits to be built, a share of it each, however few
        // the benches (D-487); a trade of the bench by those.
        let waiting = |role: u32| Calls::from([(role, (30, 1, 0))]);
        let share = 30_u32.div_ceil(W.asks.dig_share);
        assert!(share > 1);
        assert_eq!(
            wanted(roles::MASON, &waiting(roles::MASON), 9, W.asks),
            share
        );
        assert_eq!(wanted(roles::SMITH, &waiting(roles::SMITH), 9, W.asks), 1);
        assert_eq!(wanted(roles::MINER, &calls, 6, W.asks), 1);
        assert_eq!(
            wanted(roles::MINER, &Calls::from([(0, (13, 0, 0))]), 6, W.asks),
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
            .map(|role| wanted(role, &calls, 6, W.asks))
            .to_vec();
        assert_eq!(counted, vec![2, 1, 2, 1]);
        // The manager weighs it by time too: three miners, three
        // woodcutters, one smith; the cook's time it does not know yet.
        let manager = Asks {
            measured: true,
            ..W.asks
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
        let quiet = Calls::from([(roles::MINER, (2, 0, 0))]);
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

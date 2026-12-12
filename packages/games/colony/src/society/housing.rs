//! Homes (D-169): at each payday, rent is paid and the tenant who cannot
//! pay is put out; a dwarf with no home buys the finest room it can pay
//! for, or else rents the finest whose rent its wage pays; a tenant who
//! can pay for the colony's room it rents buys it; and a dwarf with a
//! home of its own and coins enough buys another room to let, while
//! some have none. The colony asks of a room it lets its rent, of what
//! the room is worth; a landlord as much, the more the more there are
//! without a home than rooms to let.

use super::treasury::share;
use std::collections::BTreeMap;

/// A room as the market sees it: its door, its worth, whose it is (none
/// the colony's), and who rents it, for how much.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Home {
    pub(crate) door: u32,
    pub(crate) worth: u32,
    pub(crate) owner: Option<u32>,
    pub(crate) tenant: Option<u32>,
    pub(crate) rent: u32,
}

/// A dwarf as the market sees it: what it has, coins and what the colony
/// owes it, less what it owes, and the wage it earned last.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Means {
    pub(crate) dwarf: u32,
    pub(crate) wealth: i64,
    pub(crate) earned: u32,
}

/// What a payday's market comes to for each dwarf: what its account
/// moves by, and the rent it paid and was paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Settled {
    pub(crate) moves: i64,
    pub(crate) rents: u32,
    pub(crate) lets: u32,
}

/// Where `dwarf` lives, of `homes`: the room it rents, or else the first
/// it owns that nobody rents.
fn home_of(homes: &[Home], dwarf: u32) -> Option<usize> {
    homes
        .iter()
        .position(|home| home.tenant == Some(dwarf))
        .or_else(|| {
            homes
                .iter()
                .position(|home| home.owner == Some(dwarf) && home.tenant.is_none())
        })
}

/// Whether nobody lives in the room `at` of `homes`: nobody rents it,
/// and its owner, if a living dwarf, lives elsewhere.
fn empty(homes: &[Home], at: usize, lives: &dyn Fn(u32) -> bool) -> bool {
    homes.get(at).is_some_and(|home| {
        home.tenant.is_none()
            && home
                .owner
                .is_none_or(|owner| !lives(owner) || home_of(homes, owner) != Some(at))
    })
}

/// Settles the payday's market in `homes`, among `dwarves`, at the
/// colony's `rate` of rent, in thousandths of a room's worth, and its
/// `tax` on what one dwarf pays another.
pub(crate) fn settle(
    homes: &mut [Home],
    dwarves: &[Means],
    rate: u32,
    tax: u32,
) -> BTreeMap<u32, Settled> {
    let mut settled: BTreeMap<u32, Settled> = BTreeMap::new();
    let mut wealth: BTreeMap<u32, i64> = dwarves
        .iter()
        .map(|means| (means.dwarf, means.wealth))
        .collect();
    let earned: BTreeMap<u32, u32> = dwarves
        .iter()
        .map(|means| (means.dwarf, means.earned))
        .collect();
    let pay = |settled: &mut BTreeMap<u32, Settled>,
               wealth: &mut BTreeMap<u32, i64>,
               who: u32,
               by: i64| {
        settled.entry(who).or_default().moves =
            settled.entry(who).or_default().moves.saturating_add(by);
        let has = wealth.entry(who).or_insert(0);
        *has = has.saturating_add(by);
    };
    // Rent paid, and the tenant who cannot pay it put out.
    for home in homes.iter_mut() {
        let Some(tenant) = home.tenant else {
            continue;
        };
        if !wealth.contains_key(&tenant) {
            home.tenant = None;
            continue;
        }
        // The colony asks its voted rent each payday (D-169): a room of
        // its own let at what was asked when it was let, nothing, stayed
        // let at nothing whatever the colony voted since (D-313). A
        // landlord's stands as agreed.
        if home.owner.is_none() {
            home.rent = share(home.worth, rate);
        }
        let rent = home.rent;
        pay(
            &mut settled,
            &mut wealth,
            tenant,
            i64::from(rent).saturating_neg(),
        );
        let paid = settled.entry(tenant).or_default();
        paid.rents = paid.rents.saturating_add(rent);
        if let Some(owner) = home.owner.filter(|owner| wealth.contains_key(owner)) {
            let kept = rent.saturating_sub(share(rent, tax));
            pay(&mut settled, &mut wealth, owner, i64::from(kept));
            let got = settled.entry(owner).or_default();
            got.lets = got.lets.saturating_add(rent);
        }
        if wealth.get(&tenant).copied().unwrap_or(0) < 0 {
            home.tenant = None;
        }
    }
    let alive: std::collections::BTreeSet<u32> = wealth.keys().copied().collect();
    let lives = |dwarf: u32| alive.contains(&dwarf);
    // The richest first.
    let mut order: Vec<u32> = wealth.keys().copied().collect();
    order.sort_by_key(|dwarf| {
        (
            std::cmp::Reverse(wealth.get(dwarf).copied().unwrap_or(0)),
            *dwarf,
        )
    });
    for &dwarf in &order {
        let has = |wealth: &BTreeMap<u32, i64>| wealth.get(&dwarf).copied().unwrap_or(0);
        match home_of(homes, dwarf) {
            // A tenant of the colony's that can pay for it buys it.
            Some(at) => {
                let home = homes[at];
                if home.owner.is_none() && has(&wealth) >= i64::from(home.worth) {
                    pay(
                        &mut settled,
                        &mut wealth,
                        dwarf,
                        i64::from(home.worth).saturating_neg(),
                    );
                    homes[at].owner = Some(dwarf);
                    homes[at].tenant = None;
                }
            }
            None => {
                // The finest of the colony's empty rooms it can pay for.
                let bought = homes
                    .iter()
                    .enumerate()
                    .filter(|&(at, home)| home.owner.is_none() && empty(homes, at, &lives))
                    .filter(|(_, home)| i64::from(home.worth) <= has(&wealth))
                    .max_by_key(|&(at, home)| (home.worth, std::cmp::Reverse(at)))
                    .map(|(at, _)| at);
                if let Some(at) = bought {
                    pay(
                        &mut settled,
                        &mut wealth,
                        dwarf,
                        i64::from(homes[at].worth).saturating_neg(),
                    );
                    homes[at].owner = Some(dwarf);
                    continue;
                }
                // Or else the finest empty one whose rent its wage pays.
                let homeless = order
                    .iter()
                    .filter(|&&other| home_of(homes, other).is_none())
                    .count();
                let empty_now = (0..homes.len())
                    .filter(|&at| empty(homes, at, &lives))
                    .count();
                let asked = |home: &Home| {
                    let rent = share(home.worth, rate);
                    if home.owner.is_some() {
                        let wanting = u64::try_from(homeless).unwrap_or(0).saturating_add(1);
                        let free = u64::try_from(empty_now).unwrap_or(0).saturating_add(1);
                        u64::from(rent)
                            .saturating_mul(wanting)
                            .checked_div(free)
                            .and_then(|rent| u32::try_from(rent).ok())
                            .unwrap_or(u32::MAX)
                    } else {
                        rent
                    }
                };
                let wage = earned.get(&dwarf).copied().unwrap_or(0);
                let rented = homes
                    .iter()
                    .enumerate()
                    .filter(|&(at, home)| empty(homes, at, &lives) && asked(home) <= wage)
                    .max_by_key(|&(at, home)| (home.worth, std::cmp::Reverse(at)))
                    .map(|(at, home)| (at, asked(home)));
                if let Some((at, rent)) = rented {
                    homes[at].tenant = Some(dwarf);
                    homes[at].rent = rent;
                }
            }
        }
    }
    // A dwarf with a home of its own buys another to let, the cheapest
    // empty of the colony's, while there are dwarves with none.
    for &dwarf in &order {
        let homeless = order.iter().any(|&other| home_of(homes, other).is_none());
        let owns_home = homes
            .iter()
            .any(|home| home.owner == Some(dwarf) && home.tenant.is_none());
        let to_let = homes
            .iter()
            .enumerate()
            .filter(|&(at, home)| home.owner.is_none() && empty(homes, at, &lives))
            .filter(|(_, home)| i64::from(home.worth) <= wealth.get(&dwarf).copied().unwrap_or(0))
            .min_by_key(|&(at, home)| (home.worth, at))
            .map(|(at, _)| at);
        if let Some(at) = to_let.filter(|_| homeless && owns_home) {
            pay(
                &mut settled,
                &mut wealth,
                dwarf,
                i64::from(homes[at].worth).saturating_neg(),
            );
            homes[at].owner = Some(dwarf);
        }
    }
    settled
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(door: u32, worth: u32) -> Home {
        Home {
            door,
            worth,
            owner: None,
            tenant: None,
            rent: 0,
        }
    }

    fn means(dwarf: u32, wealth: i64, earned: u32) -> Means {
        Means {
            dwarf,
            wealth,
            earned,
        }
    }

    #[test]
    fn a_dwarf_with_no_home_buys_the_finest_it_can_or_rents_one_its_wage_pays() {
        let mut homes = [home(1, 10), home(2, 30)];
        // Rich: buys the finer; poor: rents the other, at a fifth of it.
        let dwarves = [means(7, 40, 0), means(8, 0, 5)];
        let settled = settle(&mut homes, &dwarves, 200, 0);
        assert_eq!((homes[1].owner, homes[1].tenant), (Some(7), None));
        assert_eq!(
            (homes[0].owner, homes[0].tenant, homes[0].rent),
            (None, Some(8), 2)
        );
        assert_eq!(settled.get(&7).unwrap().moves, -30);
        // A wage too small to pay the rent rents nothing.
        let mut homes = [home(1, 10)];
        settle(&mut homes, &[means(8, 0, 1)], 200, 0);
        assert_eq!(homes[0].tenant, None);
    }

    #[test]
    fn a_tenant_of_the_colonys_pays_what_the_colony_asks_now() {
        // Let at nothing, the rent since voted a fifth: the tenant pays
        // two of the room's ten (D-313). A landlord's stands as agreed.
        let let_free = Home {
            tenant: Some(8),
            ..home(1, 10)
        };
        let mut homes = [let_free];
        let settled = settle(&mut homes, &[means(8, 6, 0)], 200, 0);
        assert_eq!((homes[0].rent, settled.get(&8).unwrap().moves), (2, -2));
        let mut homes = [Home {
            owner: Some(7),
            ..let_free
        }];
        let settled = settle(&mut homes, &[means(7, 0, 0), means(8, 6, 0)], 200, 0);
        assert_eq!((homes[0].rent, settled.get(&8).unwrap().moves), (0, 0));
    }

    #[test]
    fn a_tenant_pays_its_rent_and_is_put_out_when_it_cannot() {
        let rented = Home {
            owner: Some(7),
            tenant: Some(8),
            rent: 4,
            ..home(1, 10)
        };
        // The landlord keeps what the tax leaves of it.
        let mut homes = [rented];
        let settled = settle(&mut homes, &[means(7, 0, 0), means(8, 6, 0)], 200, 250);
        assert_eq!(settled.get(&8).unwrap().moves, -4);
        assert_eq!(
            (
                settled.get(&7).unwrap().moves,
                settled.get(&7).unwrap().lets
            ),
            (3, 4)
        );
        assert_eq!(homes[0].tenant, Some(8));
        let mut homes = [rented];
        settle(&mut homes, &[means(7, 0, 0), means(8, 2, 0)], 200, 0);
        assert_eq!(homes[0].tenant, None, "put out");
    }

    #[test]
    fn the_dead_rent_nothing_and_a_landlord_asks_the_more_the_more_want_a_home() {
        // Its tenant, 8, gone: the room stands empty.
        let mut homes = [Home {
            tenant: Some(8),
            rent: 1,
            ..home(1, 10)
        }];
        settle(&mut homes, &[means(7, 0, 0)], 200, 0);
        assert_eq!(homes[0].tenant, None);
        // A landlord's room to let, with two wanting a home and it the one
        // room empty: the colony's rent, two, by three over two: three.
        let mut homes = [
            Home {
                owner: Some(5),
                ..home(1, 10)
            },
            Home {
                owner: Some(5),
                ..home(2, 10)
            },
        ];
        let dwarves = [means(5, 0, 0), means(7, 0, 9), means(8, 0, 0)];
        settle(&mut homes, &dwarves, 200, 0);
        assert_eq!(homes[0].tenant, None, "the landlord's own");
        assert_eq!((homes[1].tenant, homes[1].rent), (Some(7), 3));
    }

    #[test]
    fn a_tenant_buys_the_colonys_room_and_a_dwarf_with_a_home_buys_another_to_let() {
        let mut homes = [
            Home {
                tenant: Some(8),
                rent: 1,
                ..home(1, 10)
            },
            home(2, 12),
        ];
        // The tenant can pay for its room; the third has no home, so the
        // richest, its own home bought, buys the other to let.
        settle(&mut homes, &[means(8, 30, 0), means(9, 0, 0)], 100, 0);
        assert_eq!((homes[0].owner, homes[0].tenant), (Some(8), None));
        assert_eq!(homes[1].owner, Some(8), "to let");
    }
}

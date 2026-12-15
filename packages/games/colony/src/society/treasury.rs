//! The colony's treasury (D-164): the gold in its coffer, each dwarf's
//! account with it, the wages it pays for work, and the tax on what one
//! dwarf pays another.

/// Thousandths: a share as a whole.
/// Not tuning: a unit numbers are counted in (D-390).
pub(crate) const WHOLE: u32 = 1000;

/// `amount`'s share of `share` thousandths, rounded down.
pub(crate) fn share(amount: u32, share: u32) -> u32 {
    u64::from(amount)
        .saturating_mul(u64::from(share))
        .checked_div(u64::from(WHOLE))
        .and_then(|part| u32::try_from(part).ok())
        .unwrap_or(u32::MAX)
}

/// What the treasury pays out in wages at a payday, of the `coffer`'s
/// gold: what is not already owed (`promised`), less the share it keeps
/// in `reserve`, in thousandths.
pub(crate) fn wages_pool(coffer: u32, promised: u32, reserve: u32) -> u32 {
    let free = coffer.saturating_sub(promised);
    free.saturating_sub(share(free, reserve.min(WHOLE)))
}

/// The interest on what a dwarf owes the colony, by its `balance`, at a
/// payday: of what it owes beyond the `limit` the colony voted, the
/// `interest` in thousandths, rounded up (D-329).
pub(crate) fn interest_due(balance: i32, limit: u32, interest: u32) -> u32 {
    let beyond = balance.min(0).unsigned_abs().saturating_sub(limit);
    let due = u64::from(beyond)
        .saturating_mul(u64::from(interest))
        .div_ceil(u64::from(WHOLE));
    u32::try_from(due).unwrap_or(u32::MAX)
}

/// Each worker's wage out of `pool`, by the ticks it `worked`, in the
/// order given: its share of the work, rounded down, and the coins the
/// rounding leaves over one each to the largest remainders, the earlier
/// first, so that the whole pool is paid to those who worked (D-319).
pub(crate) fn wages(pool: u32, worked: &[u32]) -> Vec<u32> {
    let total: u64 = worked.iter().map(|&ticks| u64::from(ticks)).sum();
    let shares: Vec<(u64, u64)> = worked
        .iter()
        .map(|&ticks| {
            let owed = u64::from(pool).saturating_mul(u64::from(ticks));
            (
                owed.checked_div(total).unwrap_or(0),
                owed.checked_rem(total).unwrap_or(0),
            )
        })
        .collect();
    let paid: u64 = shares.iter().map(|&(whole, _)| whole).sum();
    let left = usize::try_from(u64::from(pool).saturating_sub(paid)).unwrap_or(0);
    let mut order: Vec<usize> = (0..shares.len()).filter(|&i| shares[i].1 > 0).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(shares[i].1));
    let mut wages: Vec<u32> = shares
        .iter()
        .map(|&(whole, _)| u32::try_from(whole).unwrap_or(u32::MAX))
        .collect();
    for &i in order.iter().take(left) {
        wages[i] = wages[i].saturating_add(1);
    }
    wages
}

/// `balance` moved by `by`, either way, as far as it goes.
pub(crate) fn moved(balance: i32, by: i64) -> i32 {
    let moved = i64::from(balance).saturating_add(by);
    i32::try_from(moved.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_treasury_pays_out_its_free_gold_but_what_it_keeps_in_reserve() {
        // 100 in the coffer, 20 of it owed already: 80 free, a quarter
        // kept.
        assert_eq!(wages_pool(100, 20, 250), 60);
        assert_eq!(wages_pool(10, 20, 0), 0, "owing more than it holds");
        assert_eq!(wages_pool(100, 0, 2000), 0, "a reserve of the whole");
    }

    #[test]
    fn debt_beyond_the_limit_costs_the_interest_rounded_up() {
        assert_eq!(interest_due(-100, 20, 100), 8);
        assert_eq!(interest_due(-25, 20, 100), 1, "rounded up");
        assert_eq!(interest_due(-20, 20, 100), 0, "within the limit");
        assert_eq!(interest_due(50, 20, 100), 0, "owed, not owing");
    }

    #[test]
    fn a_wage_is_a_share_of_the_pool_by_the_work_done() {
        assert_eq!(wages(60, &[100, 200, 0]), vec![20, 40, 0]);
        assert_eq!(
            wages(10, &[1, 1, 1]),
            vec![4, 3, 3],
            "the rest to the first"
        );
        assert_eq!(
            wages(3, &[10, 10, 10, 10, 10, 10, 10, 10]),
            vec![1, 1, 1, 0, 0, 0, 0, 0]
        );
        assert_eq!(wages(3, &[1, 3, 0]), vec![1, 2, 0], "the larger remainder");
        assert_eq!(
            wages(2, &[1, 1, 0]),
            vec![1, 1, 0],
            "none to who did not work"
        );
        assert_eq!(wages(10, &[0, 0]), vec![0, 0], "no work, no wage");
    }

    #[test]
    fn a_balance_moves_either_way_as_far_as_it_goes() {
        assert_eq!(moved(5, -8), -3);
        assert_eq!(moved(i32::MAX, 1), i32::MAX);
        assert_eq!(share(7, 500), 3);
    }
}

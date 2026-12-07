//! The colony's treasury (D-164): the gold in its coffer, each dwarf's
//! account with it, the wages it pays for work, and the tax on what one
//! dwarf pays another.

/// Thousandths: a share as a whole.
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

/// Each worker's wage out of `pool`, by the ticks it `worked`, in the
/// order given: its share of the work, rounded down, so that no more is
/// paid than the pool holds.
pub(crate) fn wages(pool: u32, worked: &[u32]) -> Vec<u32> {
    let total: u64 = worked.iter().map(|&ticks| u64::from(ticks)).sum();
    worked
        .iter()
        .map(|&ticks| {
            u64::from(pool)
                .saturating_mul(u64::from(ticks))
                .checked_div(total)
                .and_then(|wage| u32::try_from(wage).ok())
                .unwrap_or(0)
        })
        .collect()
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
    fn a_wage_is_a_share_of_the_pool_by_the_work_done() {
        assert_eq!(wages(60, &[100, 200, 0]), vec![20, 40, 0]);
        assert_eq!(wages(10, &[1, 1, 1]), vec![3, 3, 3], "rounded down");
        assert_eq!(wages(10, &[0, 0]), vec![0, 0], "no work, no wage");
    }

    #[test]
    fn a_balance_moves_either_way_as_far_as_it_goes() {
        assert_eq!(moved(5, -8), -3);
        assert_eq!(moved(i32::MAX, 1), i32::MAX);
        assert_eq!(share(7, 500), 3);
    }
}

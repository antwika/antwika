//! How the colony governs itself (D-165): what each grown dwarf would
//! have, by what it lives on and its temper, and the middle of what all
//! would have, which no majority would overturn; and its offices, each
//! to the dwarf most of them think best of.

use super::treasury::WHOLE;
use std::collections::BTreeMap;

/// The middle of `wants`, the lower of two: what no more than half would
/// have lower, nor more than half higher; none of none.
pub(crate) fn middle(mut wants: Vec<u32>) -> Option<u32> {
    wants.sort_unstable();
    let at = wants.len().checked_sub(1)? / 2;
    wants.get(at).copied()
}

/// The share, in thousandths, that `mine` is of `mine` and `theirs`
/// together: what a dwarf would have of a thing that pays it the one and
/// costs it the other; half, with neither, as it gains or loses nothing.
pub(crate) fn share_of(mine: u32, theirs: u32) -> u32 {
    let all = u64::from(mine).saturating_add(u64::from(theirs));
    if all == 0 {
        return WHOLE / 2;
    }
    u64::from(mine)
        .saturating_mul(u64::from(WHOLE))
        .checked_div(all)
        .and_then(|share| u32::try_from(share).ok())
        .unwrap_or(WHOLE)
}

/// How thrifty `thrift` is within its species' bounds, `least` to
/// `most`, in thousandths: the reserve it would have the treasury keep.
pub(crate) fn thrifty(thrift: u32, (least, most): (u32, u32)) -> u32 {
    let span = most.saturating_sub(least);
    if span == 0 {
        return WHOLE / 2;
    }
    u64::from(thrift.clamp(least, most).saturating_sub(least))
        .saturating_mul(u64::from(WHOLE))
        .checked_div(u64::from(span))
        .and_then(|share| u32::try_from(share).ok())
        .unwrap_or(WHOLE)
}

/// The interest a dwarf would have on debt beyond the limit (D-329): in
/// debt itself, none; else its `thrifty` share of the `most` any would
/// have.
pub(crate) fn interest_wanted(balance: i32, thrifty: u32, most: u32) -> u32 {
    if balance < 0 {
        0
    } else {
        super::treasury::share(most, thrifty)
    }
}

/// The judge's ruling on a debtor (D-330), by its `mercy`: how much it
/// cares for others, in thousandths of its species' bounds, and how warm
/// it is to the debtor: two thirds or more dismiss it (0); under a
/// third, the cell, if the colony has one `ready`, a chain in it (D-331);
/// else it is to work the debt off (`SENTENCE_WORK`).
pub(crate) fn debt_ruling(mercy: i64, ready: bool) -> u32 {
    let third = i64::from(WHOLE).checked_div(3).unwrap_or(0);
    if mercy >= third.saturating_mul(2) {
        0
    } else if mercy < third && ready {
        super::SENTENCE_CELL
    } else {
        super::SENTENCE_WORK
    }
}

/// Whom each voter, of `voters`, would have in an office: of the
/// `candidates` but itself, the one it feels warmest to, by `warmth`;
/// of equals, the first; none, if it feels nothing for any.
pub(crate) fn choice(
    voter: u32,
    candidates: &[u32],
    warmth: &dyn Fn(u32, u32) -> Option<i32>,
) -> Option<u32> {
    candidates
        .iter()
        .copied()
        .filter(|&other| other != voter)
        .filter_map(|other| Some((other, warmth(voter, other)?)))
        .max_by_key(|&(other, warm)| (warm, std::cmp::Reverse(other)))
        .map(|(other, _)| other)
}

/// The winner of `votes`: who has the most; of equals, the one who holds
/// the office, the `incumbent`, or else the first; with no votes, the
/// incumbent still, if it may hold it, or else the first who may.
pub(crate) fn elect(votes: &[u32], incumbent: Option<u32>, may: &[u32]) -> Option<u32> {
    let mut tally: BTreeMap<u32, usize> = BTreeMap::new();
    for &vote in votes.iter().filter(|vote| may.contains(vote)) {
        let count = tally.entry(vote).or_insert(0);
        *count = count.saturating_add(1);
    }
    let most = tally.values().copied().max();
    let Some(most) = most else {
        return incumbent
            .filter(|holder| may.contains(holder))
            .or_else(|| may.first().copied());
    };
    let tied: Vec<u32> = tally
        .iter()
        .filter(|&(_, &count)| count == most)
        .map(|(&who, _)| who)
        .collect();
    incumbent
        .filter(|holder| tied.contains(holder))
        .or_else(|| tied.first().copied())
}

/// Where a dwarf stands to the colony's rooms, for the rent it would
/// have (D-310, D-311).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lodging {
    /// It rents one, paying or not.
    Tenant,
    /// It lives in its own.
    Owner,
    /// It has none: what its last wage would pay of the cheapest empty
    /// room, in thousandths of its worth, if any.
    Homeless(u32),
}

/// The share of the colony's free gold a dwarf would have its plan's work
/// come to (D-334), in thousandths: the less thrifty it is, `thrift` its
/// thrift within its species' bounds as [`thrifty`] has it, the more; and
/// with no home of its own, halfway again to the whole, as it lacks what
/// building would give it.
pub(crate) fn build_wanted(thrift: u32, homeless: bool) -> u32 {
    let spend = WHOLE.saturating_sub(thrift.min(WHOLE));
    if homeless {
        spend.saturating_add(WHOLE).checked_div(2).unwrap_or(spend)
    } else {
        spend
    }
}

/// The rent a dwarf would have, in thousandths of a room's worth: who
/// lets or rents, by the share it is paid of it; a tenant, nothing; one
/// in its own, as the tax, by the share of its living its wages are,
/// which the colony's rents pay; one with no home, what its wage pays.
/// Never more than half.
pub(crate) fn rent_wanted(
    (lets, rents): (u32, u32),
    (wages, takings): (u32, u32),
    lodging: Lodging,
) -> u32 {
    let wanted = if lets > 0 || rents > 0 {
        share_of(lets, rents)
    } else {
        match lodging {
            Lodging::Tenant => 0,
            Lodging::Owner => share_of(wages, takings),
            Lodging::Homeless(affords) => affords.saturating_mul(2),
        }
    };
    (wanted / 2).min(WHOLE / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_less_thrifty_and_the_homeless_would_build_more() {
        assert_eq!(build_wanted(800, false), 200);
        assert_eq!(build_wanted(800, true), 600);
        assert_eq!(build_wanted(2000, false), 0, "thrift past the whole");
    }

    #[test]
    fn the_rent_each_would_have_by_what_it_lives_on_and_where() {
        // A landlord, wholly: half; one who rents, wholly: nothing.
        assert_eq!(rent_wanted((10, 0), (0, 0), Lodging::Owner), 500);
        assert_eq!(rent_wanted((0, 10), (0, 0), Lodging::Tenant), 0);
        // A tenant paying nothing, nothing; one in its own living on its
        // wages, half; one with no home, what its wage pays, at most half.
        assert_eq!(rent_wanted((0, 0), (5, 0), Lodging::Tenant), 0);
        assert_eq!(rent_wanted((0, 0), (5, 0), Lodging::Owner), 500);
        assert_eq!(rent_wanted((0, 0), (0, 5), Lodging::Owner), 0);
        assert_eq!(rent_wanted((0, 0), (0, 0), Lodging::Homeless(222)), 222);
        assert_eq!(rent_wanted((0, 0), (0, 0), Lodging::Homeless(900)), 500);
    }

    #[test]
    fn the_middle_is_what_no_majority_would_overturn() {
        assert_eq!(middle(vec![900, 100, 300]), Some(300));
        assert_eq!(middle(vec![100, 300, 900, 1000]), Some(300), "the lower");
        assert_eq!(middle(vec![]), None);
    }

    #[test]
    fn a_dwarf_would_have_the_more_of_what_pays_it_the_more() {
        assert_eq!(share_of(30, 10), 750);
        assert_eq!(share_of(0, 10), 0);
        assert_eq!(share_of(0, 0), 500, "neither");
        assert_eq!(thrifty(9, (6, 12)), 500);
        assert_eq!(thrifty(20, (6, 12)), 1000);
        assert_eq!(thrifty(6, (6, 6)), 500, "no span");
    }

    #[test]
    fn each_votes_for_the_one_it_feels_warmest_to_and_the_most_votes_win() {
        let warmth = |who: u32, whom: u32| match (who, whom) {
            (1, 2) => Some(50),
            (1, 3) => Some(90),
            (2, 3) => Some(10),
            (3, 2) => Some(10),
            _ => None,
        };
        let all = [1, 2, 3];
        let votes: Vec<u32> = all
            .iter()
            .filter_map(|&voter| choice(voter, &all, &warmth))
            .collect();
        assert_eq!(votes, vec![3, 3, 2]);
        assert_eq!(elect(&votes, Some(2), &all), Some(3));
        // Tied, the holder keeps it; with none, it keeps it too, while it
        // may hold it.
        assert_eq!(elect(&[2, 3], Some(2), &all), Some(2));
        assert_eq!(elect(&[3, 2], None, &all), Some(2), "the first");
        assert_eq!(elect(&[], Some(2), &all), Some(2));
        assert_eq!(elect(&[], Some(9), &all), Some(1), "a holder gone");
        assert_eq!(elect(&[], None, &[]), None);
    }

    #[test]
    fn a_debtor_would_have_no_interest_and_the_rest_by_their_thrift() {
        assert_eq!(interest_wanted(-5, 1000, 100), 0);
        assert_eq!(interest_wanted(0, 500, 100), 50);
        assert_eq!(interest_wanted(30, 1000, 100), 100);
    }

    #[test]
    fn a_merciful_judge_dismisses_a_debtor_and_the_rest_have_it_work() {
        assert_eq!(debt_ruling(900, true), 0);
        assert_eq!(debt_ruling(600, true), super::super::SENTENCE_WORK);
        assert_eq!(debt_ruling(400 + 300, true), 0, "warm to it");
        assert_eq!(
            debt_ruling(-50, false),
            super::super::SENTENCE_WORK,
            "no cell"
        );
        assert_eq!(debt_ruling(-50, true), super::super::SENTENCE_CELL);
        assert_eq!(debt_ruling(200, true), super::super::SENTENCE_CELL);
    }
}

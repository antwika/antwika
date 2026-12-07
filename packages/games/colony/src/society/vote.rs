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

#[cfg(test)]
mod tests {
    use super::*;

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
}

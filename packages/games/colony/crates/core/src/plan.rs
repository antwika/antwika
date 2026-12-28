//! What the plan shares with the rest of the colony (D-125).

use super::*;

/// The way from a doorway into its room, by its door's mark's `what`
/// (D-168): up, left, right or down.
pub const INTO: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

/// The middle of the room a door at `door` opens into, `into` it: two
/// tiles in.
pub fn room_middle((x, y, z): Spot, (dx, dy): (i32, i32)) -> Spot {
    (
        x.saturating_add(dx.saturating_mul(2)),
        y.saturating_add(dy.saturating_mul(2)),
        z,
    )
}

/// The tiles within `reach` of `(x, y, z)` each way, on its level.
pub fn square((x, y, z): Spot, reach: i32) -> impl Iterator<Item = Spot> {
    let near = reach.saturating_neg();
    (near..=reach).flat_map(move |dy| {
        (near..=reach).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy), z))
    })
}

/// Whether the floor round `at`, `open` or not, stays joined with
/// something solid standing there: each open tile beside it still walked
/// to from the others by those round it, so that nobody is shut in
/// (D-497). Only the ring round it is looked at: a longer way round there
/// may be does not count.
pub fn leaves_joined(open: impl Fn((i32, i32)) -> bool, (x, y): (i32, i32)) -> bool {
    const RING: [(i32, i32); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    let ring = RING.map(|(dx, dy)| open((x.saturating_add(dx), y.saturating_add(dy))));
    // The runs of open tiles round it that have one of the four beside it.
    let from = ring.iter().position(|&open| !open);
    let Some(from) = from else { return true };
    let (mut runs, mut beside) = (0_u32, false);
    // Once round from there, ending on it.
    let round = (0..ring.len()).cycle().skip(from.saturating_add(1));
    for at in round.take(ring.len()) {
        if ring[at] {
            beside |= at.is_multiple_of(2);
        } else {
            runs = runs.saturating_add(u32::from(beside));
            beside = false;
        }
    }
    runs <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_thing_leaves_the_floor_joined_at_a_dead_end_and_not_in_a_passage() {
        let joined = |open: &[(i32, i32)]| leaves_joined(|at| open.contains(&at), (0, 0));
        assert!(joined(&[]) && joined(&[(0, 1)]));
        assert!(!joined(&[(0, 1), (0, -1)]), "a passage");
        assert!(!joined(&[(0, 1), (1, 0)]), "round a corner of rock");
        assert!(joined(&[(0, 1), (1, 1), (1, 0)]), "round it by the corner");
        assert!(joined(&[(0, 1), (1, -1)]), "a corner is not beside it");
        let all: Vec<(i32, i32)> = (-1..=1)
            .flat_map(|y| (-1..=1).map(move |x| (x, y)))
            .collect();
        assert!(joined(&all), "open floor");
    }
}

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

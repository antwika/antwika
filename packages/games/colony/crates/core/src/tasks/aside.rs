//! Room for each to stand in (D-651): of those who stand on one tile, one
//! keeps it, and the rest step to a free tile beside it, if there is one and
//! nothing holds them where they are. Never a rule of what may be: with no
//! free tile, they stand together as before, and whoever walks squeezes past
//! (D-427).

use super::*;
use common_components::Destination;

/// Who stands where, and the tiles nobody is to step to.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// Those standing on each tile, each whether it may step aside, in the
    /// order they keep it: first those whose place that is, at their work or
    /// where they were going; then by slot.
    on: BTreeMap<Spot, Vec<(bool, u32)>>,
    /// Where anybody is, or is headed for.
    taken: BTreeSet<Spot>,
    /// Where nobody is to stand about: it is in the way of what is built there.
    kept: BTreeSet<Spot>,
}

impl Standing {
    /// As it is now, of `bodies`, each its slot, where it is, where it is
    /// headed, and whether it is at its work there.
    pub fn of(bodies: impl Iterator<Item = (u32, Spot, Destination, bool)>) -> Self {
        let mut standing = Self::default();
        for (slot, at, to, works) in bodies {
            let goal = (to.x, to.y, to.z);
            standing.taken.insert(at);
            if to.set || to.aside {
                standing.taken.insert(goal);
            }
            // One on its way, or making room already, stands nowhere.
            if works || goal == at || !(to.set || to.aside) {
                let loose = !to.set;
                standing.on.entry(at).or_default().push((loose, slot));
            }
        }
        standing.on.values_mut().for_each(|who| who.sort_unstable());
        standing
    }

    /// The same, with nobody to stand about on `kept` who need not (D-709).
    #[must_use]
    pub fn clear_of(mut self, kept: BTreeSet<Spot>) -> Self {
        self.kept = kept;
        self
    }

    /// Where the one in `slot`, standing at `at` with nowhere to go, steps
    /// to: the nearest tile `free` says it may, if another keeps the one it is
    /// on. Of several who make room at once, each to another.
    pub fn aside(&self, slot: u32, at: Spot, free: impl Fn(Spot) -> bool) -> Option<Spot> {
        let who = self.on.get(&at)?;
        let turn = who.iter().position(|&it| it == (true, slot))?;
        // In the way, even the first of them goes.
        let turn = if self.kept.contains(&at) {
            turn
        } else {
            turn.checked_sub(1)?
        };
        // Straight beside it before a corner, the shorter step.
        const BESIDE: [(i32, i32); 8] = [
            (0, 1),
            (1, 0),
            (-1, 0),
            (0, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ];
        let beside = BESIDE
            .iter()
            .map(|&(dx, dy)| (at.0.saturating_add(dx), at.1.saturating_add(dy), at.2))
            .filter(|to| !self.taken.contains(to) && free(*to));
        // Out of what is to be kept clear, or, with no such tile, nearer to that.
        let clear = beside.clone().filter(|to| !self.kept.contains(to));
        clear.chain(beside).nth(turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOWHERE: Destination = Destination {
        x: 0,
        y: 0,
        set: false,
        z: 0,
        hold: 0,
        aside: false,
    };

    #[test]
    fn of_those_on_one_tile_one_keeps_it_and_each_other_steps_to_a_tile_of_its_own() {
        let at = (5, 5, 1);
        let here = Destination {
            z: 1,
            ..Destination::to(5, 5)
        };
        let away = Destination {
            z: 1,
            ..Destination::to(5, 6)
        };
        let standing = Standing::of(
            [
                (1, at, NOWHERE, false),
                (2, at, NOWHERE, false),
                (3, at, here, true),
                (4, (9, 9, 1), away, false),
                (5, (7, 7, 1), NOWHERE, false),
            ]
            .into_iter(),
        );
        let to = |slot| standing.aside(slot, at, |_| true);
        // The one at its work keeps it; the tile another is headed for is
        // not free.
        assert_eq!((to(3), to(4)), (None, None));
        assert_eq!((to(1), to(2)), (Some((6, 5, 1)), Some((4, 5, 1))));
        // One alone stays, and so do those with nowhere to go.
        assert_eq!(standing.aside(5, (7, 7, 1), |_| true), None);
        assert_eq!(standing.aside(1, at, |_| false), None);
        assert_eq!(standing.aside(1, (1, 1, 1), |_| true), None);
        // In the way of what is built, one alone goes too (D-709): off it, or, in the
        // middle of it, on till it is.
        let round = |reach: i32| {
            let all = (-reach..=reach).flat_map(|dx| (-reach..=reach).map(move |dy| (dx, dy)));
            all.map(|(dx, dy)| (7 + dx, 7 + dy, 1))
                .collect::<BTreeSet<Spot>>()
        };
        let off = |reach: i32| {
            let standing = standing.clone().clear_of(round(reach));
            standing.aside(5, (7, 7, 1), |_| true)
        };
        assert_eq!((off(0), off(1)), (Some((7, 8, 1)), Some((7, 8, 1))));
    }
}

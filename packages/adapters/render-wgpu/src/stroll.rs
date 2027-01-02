//! Where one that walks is drawn off the tiles it goes by (D-670). In the
//! simulation it steps from tile to tile, along a row, a column or a diagonal; over
//! open ground to somewhere that lies neither way, those steps are stairs, and it is
//! drawn on the straight line along them instead. At its work it is drawn a little
//! nearer to what it works at (D-672). From the one to the other it goes smoothly.

use crate::scene::Bounds;

/// A place, in tiles.
type Place = (f32, f32);

/// How far off where it is one is drawn at the most, in tiles.
const MOST: f32 = 0.7;
/// How much nearer to where it is to be drawn it comes a tick, at the least; and of
/// each tile it goes, as its steps swing from one side of the line to the other.
const EASE: f32 = 0.07;
const SWINGS: f32 = 0.8;
/// How many ticks it is where it is, till it stands there.
const STANDS: u32 = 2;
/// How wide it is to either side, in tiles.
const WIDE: f32 = 0.34;
/// How far ahead on its line is looked for what is in the way, in half tiles.
const AHEAD: u8 = 3;

/// One that walks, as it was last seen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stroll {
    /// How far from where it is it is drawn.
    pub off: Place,
    /// Where it is, and for how many ticks it has been.
    at: Place,
    pub still: u32,
    /// The line it goes along.
    line: Option<(Place, Place)>,
}

/// The ground, and what on it is in the way.
pub(crate) struct Open {
    pub bounds: Bounds,
    /// Each of its tiles, row by row, whether it is no floor or stood on.
    pub closed: Vec<bool>,
}

impl Open {
    /// The number of the tile `(x, y)` among those there are.
    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        let (wide, high) = (self.bounds.width, self.bounds.height);
        let x = u32::try_from(x - self.bounds.x).ok().filter(|x| *x < wide);
        let y = u32::try_from(y - self.bounds.y).ok().filter(|y| *y < high);
        Some((y? * wide + x?) as usize)
    }

    /// Something that stands on the tile `at`.
    pub fn close(&mut self, at: (i32, i32)) {
        let at = self.index(at).and_then(|at| self.closed.get_mut(at));
        at.into_iter().for_each(|closed| *closed = true);
    }

    /// Whether one drawn `at` is over no tile but those it may be.
    fn free(&self, at: Place) -> bool {
        let tiles = |at: f32| {
            let (from, to) = (at + 0.5 - WIDE, at + 0.5 + WIDE);
            (from.floor() as i32)..=(to.floor() as i32)
        };
        let floor = |at| self.index(at).is_some_and(|at| !self.closed[at]);
        tiles(at.1).all(|y| tiles(at.0).all(|x| floor((x, y))))
    }
}

fn added(a: Place, b: Place, by: f32) -> Place {
    (a.0 + b.0 * by, a.1 + b.1 * by)
}

/// From `at` to the line from `from` to `to` the shortest way, and which way along
/// it that goes.
fn aside(at: Place, (from, to): (Place, Place)) -> Option<(Place, Place)> {
    let long = added(to, from, -1.0);
    let length = long.0.hypot(long.1);
    let along = (length > 0.01).then(|| (long.0 / length, long.1 / length))?;
    let own = added(at, from, -1.0);
    let gone = own.0 * along.0 + own.1 * along.1;
    Some((added(added(from, along, gone), at, -1.0), along))
}

impl Stroll {
    /// One first seen `at`.
    pub fn new(at: Place) -> Self {
        Self {
            off: (0.0, 0.0),
            at,
            still: STANDS,
            line: None,
        }
    }

    /// As it is so many `ticks` later, `at` where it is then: on its way straight
    /// `to` somewhere, or, where it stands, drawn `nearer` to what it is at.
    pub fn next(self, at: Place, to: Place, nearer: Place, open: &Open, ticks: u64) -> Self {
        let went = added(at, self.at, -1.0);
        let went = went.0.hypot(went.1);
        let still = if went > 0.0 { 0 } else { self.still + 1 };
        let walks = still < STANDS;
        // The line it is on, if it goes there still; or from where it is drawn, if it
        // was on one, and else from where it was.
        let (on, here) = (self.line, added(at, self.off, 1.0));
        let line = match on.filter(|_| walks) {
            Some((_, end)) if end != to => Some((here, to)),
            None => walks.then_some((self.at, to)),
            on => on,
        };
        // One that goes round something begins its line anew from there.
        let far = |line: (Place, Place)| {
            let off = aside(at, line).map_or((0.0, 0.0), |it| it.0);
            off.0.hypot(off.1) > MOST
        };
        let line = line.map(|line| if far(line) { (at, to) } else { line });
        let wants = match line.and_then(|line| aside(at, line)) {
            Some((off, along)) => {
                let on = added(at, off, 1.0);
                let left = (to.0 - on.0) * along.0 + (to.1 - on.1) * along.1;
                let mut ahead = (0..=AHEAD).map(|half| f32::from(half) / 2.0);
                let free = ahead.all(|by| open.free(added(on, along, by.min(left.max(0.0)))));
                if free { off } else { (0.0, 0.0) }
            }
            None if walks => (0.0, 0.0),
            None => nearer,
        };
        let by = added(wants, self.off, -1.0);
        let all = by.0.hypot(by.1);
        let may = EASE * ticks as f32 + went * SWINGS;
        Self {
            off: added(self.off, by, (may / all.max(1e-6)).min(1.0)),
            at,
            still,
            line,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tiles of `rows` that are `#` closed.
    fn ground(rows: &[&str]) -> Open {
        let tiles = rows.iter().flat_map(|row| row.bytes());
        Open {
            closed: tiles.map(|tile| tile == b'#').collect(),
            bounds: Bounds {
                x: 0,
                y: 0,
                width: rows[0].len() as u32,
                height: rows.len() as u32,
            },
        }
    }

    /// Where one is drawn that goes by `tiles`, six ticks a tile and eight across a
    /// corner, and then stands so long; each with where it is.
    fn walk(open: &Open, tiles: &[(i32, i32)], stands: u32) -> Vec<(Place, Place)> {
        let place = |at: (i32, i32)| (at.0 as f32, at.1 as f32);
        let to = place(*tiles.last().unwrap());
        let mut stroll = Stroll::new(place(tiles[0]));
        let mut all = Vec::new();
        let mut step = |at: Place| {
            stroll = stroll.clone().next(at, to, (0.0, 0.25), open, 1);
            all.push((added(at, stroll.off, 1.0), at));
        };
        for pair in tiles.windows(2) {
            let (from, to) = (place(pair[0]), place(pair[1]));
            let by = added(to, from, -1.0);
            let ticks = if by.0 * by.1 == 0.0 { 6_u8 } else { 8 };
            for tick in 1..=ticks {
                step(added(from, by, f32::from(tick) / f32::from(ticks)));
            }
        }
        (0..stands).for_each(|_| step(to));
        all
    }

    /// Steps that slant, over as open a floor as there is.
    const STAIRS: [(i32, i32); 9] = [
        (1, 1),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 3),
        (6, 3),
        (7, 4),
        (8, 4),
        (9, 5),
    ];

    #[test]
    fn steps_that_slant_are_drawn_as_a_straight_line() {
        let open = ground(&["............"; 8]);
        let all = walk(&open, &STAIRS, 0);
        // Once it is under way, it is on the line, and goes along it each tick.
        for pair in all[3..].windows(2) {
            let (x, y) = pair[1].0;
            assert!((y - 1.0 - (x - 1.0) / 2.0).abs() < 0.03, "{pair:?}");
            let by = added(pair[1].0, pair[0].0, -1.0);
            assert!((by.1 / by.0 - 0.5).abs() < 0.2, "{pair:?}");
        }
        assert!(all.iter().any(|it| it.0 != it.1));
        assert_eq!(all.last().unwrap().0, (9.0, 5.0), "where it is going");
    }

    #[test]
    fn nothing_in_the_way_is_walked_through() {
        // A way that slants past a rock on either side of it, and one between two.
        let rows = [
            "............",
            "............",
            ".#..........",
            "....##......",
            "......#.....",
            "............",
            "............",
        ];
        let open = ground(&rows);
        for (drawn, at) in walk(&open, &STAIRS, 0) {
            assert!(open.free(drawn) || !open.free(at), "{drawn:?} {at:?}");
        }
        // Nor anything off the ground there is, nor what comes to stand on it.
        assert!(!open.free((-0.5, 1.0)) && open.free((0.0, 0.0)));
        let mut open = open;
        open.close((0, 0));
        open.close((90, 0));
        assert!(!open.free((0.0, 0.0)) && open.free((1.0, 0.0)));
    }

    #[test]
    fn one_that_goes_round_something_is_drawn_near_where_it_is() {
        let open = ground(&["............"; 8]);
        let round = [
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 4),
            (6, 3),
            (7, 2),
            (8, 1),
        ];
        let all = walk(&open, &round, 0);
        let far = all.iter().map(|(drawn, at)| {
            let off = added(*drawn, *at, -1.0);
            off.0.hypot(off.1)
        });
        assert!(far.fold(0.0, f32::max) <= MOST);
        for pair in all.windows(2) {
            let by = added(pair[1].0, pair[0].0, -1.0);
            assert!(by.0.hypot(by.1) < 0.4, "no leap: {pair:?}");
        }
        // Another place to go to, from where it is drawn.
        let mut stroll = Stroll::new((3.0, 3.0));
        stroll = stroll.next((3.2, 3.0), (8.0, 5.0), (0.0, 0.0), &open, 1);
        stroll = stroll.next((3.4, 3.0), (8.0, 5.0), (0.0, 0.0), &open, 1);
        let from = added((3.4, 3.0), stroll.off, 1.0);
        let turned = stroll.next((3.5, 3.0), (8.0, 1.0), (0.0, 0.0), &open, 1);
        assert!(from.1 > 3.0 && turned.line.unwrap().1 == (8.0, 1.0));
    }

    #[test]
    fn at_its_work_it_comes_nearer_and_goes_back_as_it_leaves() {
        let open = ground(&["............"; 8]);
        let all = walk(&open, &STAIRS, 12);
        let (last, before) = (all[all.len() - 1].0, all[all.len() - 10].0);
        assert_eq!(last, (9.0, 5.25));
        assert!(
            before.1 > 5.0 && before.1 < 5.25,
            "a little a tick: {before:?}"
        );
        let mut stroll = Stroll::new((9.0, 5.0));
        stroll.off = (0.0, 0.25);
        for tick in 1_u8..=6 {
            let at = (9.0 - f32::from(tick) / 6.0, 5.0);
            stroll = stroll.next(at, (1.0, 5.0), (0.0, 0.25), &open, 1);
        }
        assert_eq!(stroll.off, (0.0, 0.0));
    }
}

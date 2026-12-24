//! The architect's layouts (D-332), solved by wave function collapse: a
//! region of the colony, a cell a tile, each cell's tiles cut down to
//! those its ground allows and its pattern's letter names, then, cell
//! by cell, the most decided first, a tile chosen by its weight and a
//! draw, and every cell beside it left only the tiles that fit it
//! (`data/content/layout.ron`), until each holds one; a choice that
//! leaves a cell none is taken back and another tried. Integers only,
//! the draws by the counter generator: the same region, weights and seed
//! give the same layout everywhere.

/// What ground a tile may stand on, as bits: rock, floor, a thing there
/// already (built, marked, the border, a hole), or a wall.
/// Not tuning: a number that names it (D-390).
pub const ROCK: u8 = 1;
/// Not tuning: a number that names it (D-390).
pub const FLOOR: u8 = 2;
/// Not tuning: a number that names it (D-390).
pub const TAKEN: u8 = 4;
/// A wall built or marked, which a room's wall may be (D-353).
/// Not tuning: a number that names it (D-390).
pub const WALL: u8 = 8;

/// No mark: a tile built at none.
/// Not tuning: a number that names it (D-390).
pub const NO_MARK: u32 = u32::MAX;

/// A tile of the layouts: its ground, its sockets up, right, down and
/// left, the mark it is built at and that mark's `what`, and how much
/// the solver likes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub on: u8,
    pub sides: [u8; 4],
    pub mark: u32,
    pub what: u32,
    pub weight: u32,
}

impl Rule {
    /// Whether it is walked on, or through: not solid all round. On rock
    /// it is dug first.
    pub fn open(&self) -> bool {
        self.sides != *b"xxxx"
    }
}

/// A layout's shape round its middle, a letter a cell, and the tiles of
/// which it holds exactly one, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub rows: &'static [&'static str],
    pub one: u64,
}

include!(concat!(env!("OUT_DIR"), "/layout.rs"));

impl Pattern {
    /// Its width and height.
    pub fn size(&self) -> (i32, i32) {
        let height = i32::try_from(self.rows.len()).unwrap_or(0);
        let width = self
            .rows
            .first()
            .map_or(0, |row| i32::try_from(row.len()).unwrap_or(0));
        (width, height)
    }

    /// The tiles each of its cells may be, row by row, as its letters
    /// say; a letter not in `layout.ron`, none.
    pub fn letters(&self) -> Vec<u64> {
        self.rows
            .iter()
            .flat_map(|row| row.bytes())
            .map(|letter| {
                LETTERS
                    .iter()
                    .find(|&&(known, _)| known == letter)
                    .map_or(0, |&(_, tiles)| tiles)
            })
            .collect()
    }
}

impl Pattern {
    /// How many of its cells are a room's inside, its bed's among them
    /// (D-347).
    pub fn inside(&self) -> usize {
        self.rows
            .iter()
            .flat_map(|row| row.bytes())
            .filter(|&letter| letter == b'r' || letter == b'B')
            .count()
    }
}

impl Pattern {
    /// The box round its room's inside, its first and last column and
    /// row, if it has one (D-355).
    pub fn inside_box(&self) -> Option<(i32, i32, i32, i32)> {
        let cells: Vec<(i32, i32)> = self
            .rows
            .iter()
            .enumerate()
            .flat_map(|(y, row)| {
                row.bytes()
                    .enumerate()
                    .filter(|&(_, letter)| letter == b'r' || letter == b'B')
                    .map(move |(x, _)| (x, y))
            })
            .filter_map(|(x, y)| Some((i32::try_from(x).ok()?, i32::try_from(y).ok()?)))
            .collect();
        Some((
            cells.iter().map(|&(x, _)| x).min()?,
            cells.iter().map(|&(_, y)| y).min()?,
            cells.iter().map(|&(x, _)| x).max()?,
            cells.iter().map(|&(_, y)| y).max()?,
        ))
    }
}

/// The most tiles inside any bedroom's pattern: no room of the plan's is
/// larger (D-347).
pub fn most_inside() -> usize {
    BEDROOMS.iter().map(Pattern::inside).max().unwrap_or(0)
}

/// The tiles that may stand on ground of the kind `ground`: for each of
/// the sixteen grounds, worked out once (D-358).
pub fn on_ground(ground: u8) -> u64 {
    static TABLE: std::sync::OnceLock<[u64; 16]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|ground| {
            RULES
                .iter()
                .enumerate()
                .filter(|(_, rule)| usize::from(rule.on) & ground != 0)
                .fold(0, |mask, (number, _)| mask | (1 << number))
        })
    });
    table.get(usize::from(ground)).copied().unwrap_or(0)
}

/// Whether socket `a` may face socket `b`.
fn fit(a: u8, b: u8) -> bool {
    FITS.iter()
        .any(|&(one, other)| (one, other) == (a, b) || (one, other) == (b, a))
}

/// The way to a neighbour: up, right, down, left, as `sides` is ordered.
pub const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// The side of a neighbour that faces back, by the side it is on.
const FACING: [usize; 4] = [2, 3, 0, 1];
/// The sides, in order.
const SIDES: [usize; 4] = [0, 1, 2, 3];

/// For each tile and side, the tiles that may stand beside it there.
fn beside() -> &'static [[u64; 4]] {
    // The same each time: worked out once (D-479).
    static BESIDE: std::sync::LazyLock<Vec<[u64; 4]>> = std::sync::LazyLock::new(worked_beside);
    &BESIDE
}

fn worked_beside() -> Vec<[u64; 4]> {
    RULES
        .iter()
        .map(|rule| {
            let mut allowed = [0_u64; 4];
            for (side, mask) in allowed.iter_mut().enumerate() {
                let facing = FACING[side];
                *mask = RULES
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| fit(rule.sides[side], other.sides[facing]))
                    .fold(0, |mask, (number, _)| mask | (1 << number));
            }
            allowed
        })
        .collect()
}

/// A region to lay out: `width` by `height` cells, row by row, each with
/// the tiles it may still be and each tile's weight there; and the cells
/// of which exactly one holds a tile of `one`, if `one` names any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<u64>,
    pub weights: Vec<Vec<u32>>,
    pub one: u64,
}

impl Region {
    /// The cell beside `cell` on `side`, inside the region.
    fn next_to(&self, cell: usize, side: usize) -> Option<usize> {
        let width = usize::try_from(self.width).ok()?;
        let (x, y) = (cell.checked_rem(width)?, cell.checked_div(width)?);
        let (dx, dy) = STEPS[side];
        let x = i32::try_from(x).ok()?.checked_add(dx)?;
        let y = i32::try_from(y).ok()?.checked_add(dy)?;
        ((0..self.width).contains(&x) && (0..self.height).contains(&y))
            .then(|| usize::try_from(y.saturating_mul(self.width).saturating_add(x)).ok())
            .flatten()
    }
}

/// Cuts every cell of `cells` down to the tiles that fit what may be
/// beside it, and keeps exactly one tile of `one` among them, from
/// `changed` on; false once a cell has none left.
fn settle(region: &Region, cells: &mut [u64], beside: &[[u64; 4]], changed: Vec<usize>) -> bool {
    let mut queue = changed;
    loop {
        while let Some(cell) = queue.pop() {
            let here = cells[cell];
            for side in SIDES {
                let Some(next) = region.next_to(cell, side) else {
                    continue;
                };
                let allowed = (0..RULES.len())
                    .filter(|&tile| here & (1 << tile) != 0)
                    .fold(0, |mask, tile| mask | beside[tile][side]);
                let left = cells[next] & allowed;
                if left == 0 {
                    return false;
                }
                if left != cells[next] {
                    cells[next] = left;
                    queue.push(next);
                }
            }
        }
        if region.one == 0 {
            return true;
        }
        // Exactly one cell holds a tile of `one`: once one must, no other
        // may; once only one may, it must.
        let may: Vec<usize> = (0..cells.len())
            .filter(|&cell| cells[cell] & region.one != 0)
            .collect();
        let must: Vec<usize> = may
            .iter()
            .copied()
            .filter(|&cell| cells[cell] & !region.one == 0)
            .collect();
        match (may.as_slice(), must.as_slice()) {
            ([], _) | (_, [_, _, ..]) => return false,
            ([only], _) if cells[*only] & !region.one != 0 => {
                cells[*only] &= region.one;
                queue.push(*only);
            }
            (_, [one]) => {
                // Each other may be something else, or it too must.
                for &other in may.iter().filter(|&&other| other != *one) {
                    cells[other] &= !region.one;
                    queue.push(other);
                }
            }
            _ => {}
        }
        if queue.is_empty() {
            return true;
        }
    }
}

/// The tile of `untried` at `cell` drawn by its weight, `draw` a random
/// number: each tile as likely as its weight against theirs all; with
/// none weighing anything, the first.
fn pick(region: &Region, cell: usize, untried: u64, draw: u32) -> u32 {
    let tiles: Vec<u32> = (0..64_u32)
        .filter(|&tile| untried & (1 << tile) != 0)
        .collect();
    let weight = |tile: u32| {
        region
            .weights
            .get(cell)
            .and_then(|weights| weights.get(usize::try_from(tile).ok()?))
            .copied()
            .unwrap_or(0)
    };
    let total: u64 = tiles.iter().map(|&tile| u64::from(weight(tile))).sum();
    if total == 0 {
        return tiles.first().copied().unwrap_or(0);
    }
    let mut left = u64::from(draw).checked_rem(total).unwrap_or(0);
    tiles
        .iter()
        .copied()
        .find(|&tile| {
            let weight = u64::from(weight(tile));
            let here = left < weight;
            left = left.saturating_sub(weight);
            here
        })
        .unwrap_or(0)
}

/// The region laid out (D-332): a tile for each cell, every two side by
/// side fitting, exactly one of `one`'s if it names any; or none, if
/// no layout fits. `draw(n)` gives the `n`th random number. The search
/// is whole: a choice that leaves a cell no tile is taken back and the
/// next tried, so that it gives none only when none fits; it goes no
/// deeper than the region has cells.
pub fn solve(region: &Region, draw: impl Fn(u32) -> u32) -> Option<Vec<u32>> {
    let beside = beside();
    let mut cells = region.cells.clone();
    let all: Vec<usize> = (0..cells.len()).collect();
    if !settle(region, &mut cells, beside, all) {
        return None;
    }
    let mut draws = 0_u32;
    search(region, beside, cells, &draw, &mut draws)
}

/// [`solve`] from `cells`, settled.
fn search(
    region: &Region,
    beside: &[[u64; 4]],
    cells: Vec<u64>,
    draw: &impl Fn(u32) -> u32,
    draws: &mut u32,
) -> Option<Vec<u32>> {
    // The cell with the fewest tiles left of those not decided, the first
    // of those alike.
    let open = (0..cells.len())
        .filter(|&cell| cells[cell].count_ones() > 1)
        .min_by_key(|&cell| (cells[cell].count_ones(), cell));
    let Some(cell) = open else {
        return Some(cells.iter().map(|&tiles| tiles.trailing_zeros()).collect());
    };
    let mut untried = cells[cell];
    while untried != 0 {
        let tile = pick(region, cell, untried, draw(*draws));
        *draws = draws.wrapping_add(1);
        untried &= !(1 << tile);
        let mut next = cells.clone();
        next[cell] = 1 << tile;
        if settle(region, &mut next, beside, vec![cell])
            && let Some(layout) = search(region, beside, next, draw, draws)
        {
            return Some(layout);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pattern` on ground all `ground`, every tile weighing as its rule
    /// says.
    fn region_of(pattern: &Pattern, ground: impl Fn(i32, i32) -> u8) -> Region {
        let (width, height) = pattern.size();
        let letters = pattern.letters();
        let cells = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .zip(letters)
            .map(|((x, y), letter)| letter & on_ground(ground(x, y)))
            .collect::<Vec<u64>>();
        Region {
            width,
            height,
            weights: cells
                .iter()
                .map(|_| RULES.iter().map(|rule| rule.weight).collect())
                .collect(),
            cells,
            one: pattern.one,
        }
    }

    fn rule(tile: u32) -> Rule {
        RULES[usize::try_from(tile).unwrap()]
    }

    fn at(layout: &[u32], width: i32, x: i32, y: i32) -> u32 {
        layout[usize::try_from(y.saturating_mul(width).saturating_add(x)).unwrap()]
    }

    fn doors(layout: &[u32]) -> usize {
        layout
            .iter()
            .filter(|&&tile| rule(tile).mark == crate::DOOR_MARK)
            .count()
    }

    #[test]
    fn a_bedroom_dug_in_rock_has_one_door_opening_onto_floor_and_a_bed() {
        // All rock but the row below the room's ring, floor: the door
        // opens down onto it, or onto rock dug for its step.
        let region = region_of(&BEDROOM, |_, y| if y == 6 { FLOOR } else { ROCK });
        for seed in 0..20 {
            let layout = solve(&region, |n| {
                n.wrapping_mul(2_654_435_761).wrapping_add(seed)
            })
            .expect("a bedroom fits");
            assert_eq!(doors(&layout), 1, "{layout:?}");
            assert_eq!(at(&layout, 7, 3, 3), tiles::BED);
            // The door's step is floor, or rock dug.
            let (door, _) = layout
                .iter()
                .enumerate()
                .find(|&(_, &tile)| rule(tile).mark == crate::DOOR_MARK)
                .unwrap();
            let rule = rule(layout[door]);
            let side = rule.sides.iter().position(|&s| s == b's').unwrap();
            let step = region.next_to(door, side).unwrap();
            assert!(
                [tiles::FLOOR, tiles::DUG].contains(&layout[step]),
                "{layout:?}"
            );
            // In rock, a wall is built only where one is drawn: rock
            // weighs more.
            assert!(layout.iter().filter(|&&tile| tile == tiles::WALL).count() < 12);
        }
    }

    #[test]
    fn a_bedroom_on_open_ground_is_walled_round_but_for_its_door() {
        let region = region_of(&BEDROOM, |_, _| FLOOR);
        let layout = solve(&region, |n| n).expect("a room fits");
        assert_eq!(doors(&layout), 1);
        // Fifteen walls: the ring of sixteen but the door.
        assert_eq!(
            layout.iter().filter(|&&tile| tile == tiles::WALL).count(),
            15
        );
        // Never a door at a corner.
        for (x, y) in [(1, 1), (5, 1), (1, 5), (5, 5)] {
            assert_eq!(at(&layout, 7, x, y), tiles::WALL);
        }
    }

    #[test]
    fn a_bedroom_with_no_floor_or_rock_for_a_step_does_not_fit() {
        // The ring's every side faces things built: no door can open.
        let region = region_of(&BEDROOM, |x, y| {
            if x == 0 || y == 0 || x == 6 || y == 6 {
                TAKEN
            } else {
                ROCK
            }
        });
        assert_eq!(solve(&region, |n| n), None);
    }

    #[test]
    fn the_same_seed_gives_the_same_layout_and_others_may_differ() {
        let region = region_of(&BEDROOM, |_, _| FLOOR);
        let one = |seed: u32| solve(&region, |n| n.wrapping_mul(40_503).wrapping_add(seed));
        assert_eq!(one(7), one(7));
        let layouts: std::collections::BTreeSet<Vec<u32>> = (0..16).filter_map(one).collect();
        assert!(layouts.len() > 1, "the door goes on different sides");
    }

    #[test]
    fn a_bay_is_whole_and_its_site_in_its_middle() {
        let region = region_of(&BAY, |_, _| FLOOR);
        let layout = solve(&region, |n| n).expect("a bay fits");
        assert_eq!(at(&layout, 5, 2, 2), tiles::BAY_MIDDLE);
        assert_eq!(layout.iter().filter(|&&tile| tile == tiles::BAY).count(), 8);
        assert!(rule(tiles::BAY).open());
        assert!(!rule(tiles::WALL).open());
    }

    /// A door facing right or a room, then rock or rock dug: each
    /// fits beside one of the other, and `one` says which of them may
    /// be.
    fn pair(one: u64) -> Region {
        Region {
            width: 2,
            height: 1,
            cells: vec![
                1 << tiles::DOOR_LEFT | 1 << tiles::ROOM,
                1 << tiles::ROCK | 1 << tiles::DUG,
            ],
            weights: vec![vec![1; RULES.len()]; 2],
            one,
        }
    }

    #[test]
    fn a_choice_that_leaves_a_cell_nothing_is_taken_back() {
        // Exactly one door: the room leaves none, so whichever is drawn
        // first, the door, its step dug.
        for seed in 0..4 {
            let layout = solve(&pair(1 << tiles::DOOR_LEFT), |n| n.wrapping_add(seed)).unwrap();
            assert_eq!(layout, vec![tiles::DOOR_LEFT, tiles::DUG]);
        }
        // Exactly one of the door and rock dug: the door takes its step
        // dug, two; the room, rock, none. Each choice is tried, and
        // nothing fits.
        let neither = pair(1 << tiles::DOOR_LEFT | 1 << tiles::DUG);
        assert_eq!(solve(&neither, |n| n), None);
        // Weighing nothing, the first tile is drawn.
        let weightless = Region {
            width: 1,
            height: 1,
            cells: vec![1 << tiles::ROCK | 1 << tiles::DUG],
            weights: vec![vec![0; RULES.len()]],
            one: 0,
        };
        assert_eq!(solve(&weightless, |n| n), Some(vec![tiles::ROCK]));
        // Two cells that must each be a door of `one`: none, at once.
        let mut two = pair(1 << tiles::DOOR_LEFT);
        two.cells = vec![1 << tiles::DOOR_LEFT, 1 << tiles::DOOR_LEFT];
        assert_eq!(solve(&two, |n| n), None);
    }

    #[test]
    fn a_room_beside_floor_does_not_fit() {
        // Three in a row: a room inside between two cells that may be
        // floor or rock; a room never faces floor, so both are rock.
        let region = Region {
            width: 3,
            height: 1,
            cells: vec![
                1 << tiles::FLOOR | 1 << tiles::ROCK,
                1 << tiles::ROOM,
                1 << tiles::FLOOR | 1 << tiles::ROCK,
            ],
            weights: vec![vec![1; RULES.len()]; 3],
            one: 0,
        };
        assert_eq!(
            solve(&region, |n| n),
            Some(vec![tiles::ROCK, tiles::ROOM, tiles::ROCK])
        );
        let stuck = Region {
            width: 2,
            height: 1,
            cells: vec![1 << tiles::FLOOR | 1 << tiles::DUG, 1 << tiles::ROOM],
            weights: vec![vec![1; RULES.len()]; 2],
            one: 0,
        };
        assert_eq!(solve(&stuck, |n| n), None);
    }

    #[test]
    fn a_letter_not_in_the_layout_allows_nothing() {
        let odd = Pattern {
            rows: &["?"],
            one: 0,
        };
        assert_eq!(odd.letters(), vec![0]);
        assert_eq!(Pattern { rows: &[], one: 0 }.size(), (0, 0));
    }
}

//! A set of tiles as a bit grid a level (D-453): a tile looked up, put
//! in or taken out at once, and the set copied as a few words a row,
//! where a sorted set of tens of thousands of tiles cost a search for
//! each and a node for each to copy, every tick.

use crate::terrain::Spot;
use std::collections::BTreeMap;

/// Tiles, by level, a bit each: on each level a row of words for each
/// `y`, a bit for each `x`. Iterated level by level, row by row; the
/// order of a sorted set is not kept. Tiles with a negative `x` or `y`
/// it cannot hold are kept apart.
#[derive(Debug, Default, Clone)]
pub struct TileSet {
    levels: BTreeMap<i32, Vec<Vec<u64>>>,
    apart: std::collections::BTreeSet<Spot>,
    len: u32,
}

/// Where the bit of `(x, y)` is: its row, its word and the bit in it.
fn place(x: i32, y: i32) -> Option<(usize, usize, u64)> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    Some((y, x / 64, 1_u64 << (x % 64)))
}

impl TileSet {
    /// No tiles.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `at` is in the set.
    #[must_use]
    pub fn contains(&self, &(x, y, z): &Spot) -> bool {
        match place(x, y) {
            Some((row, word, bit)) => self
                .levels
                .get(&z)
                .and_then(|rows| rows.get(row))
                .and_then(|words| words.get(word))
                .is_some_and(|&bits| bits & bit != 0),
            None => self.apart.contains(&(x, y, z)),
        }
    }

    /// Puts `at` in the set: whether it was not there.
    pub fn insert(&mut self, (x, y, z): Spot) -> bool {
        let added = match place(x, y) {
            Some((row, word, bit)) => {
                let rows = self.levels.entry(z).or_default();
                if rows.len() <= row {
                    rows.resize(row.saturating_add(1), Vec::new());
                }
                let words = &mut rows[row];
                if words.len() <= word {
                    words.resize(word.saturating_add(1), 0);
                }
                let was = words[word] & bit != 0;
                words[word] |= bit;
                !was
            }
            None => self.apart.insert((x, y, z)),
        };
        self.len = self.len.saturating_add(u32::from(added));
        added
    }

    /// Takes `at` out of the set: whether it was there.
    pub fn remove(&mut self, &(x, y, z): &Spot) -> bool {
        let removed = match place(x, y) {
            Some((row, word, bit)) => self
                .levels
                .get_mut(&z)
                .and_then(|rows| rows.get_mut(row))
                .and_then(|words| words.get_mut(word))
                .is_some_and(|bits| {
                    let was = *bits & bit != 0;
                    *bits &= !bit;
                    was
                }),
            None => self.apart.remove(&(x, y, z)),
        };
        self.len = self.len.saturating_sub(u32::from(removed));
        removed
    }

    /// How many tiles it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        usize::try_from(self.len).unwrap_or(usize::MAX)
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Keeps only the tiles `keep` holds to.
    pub fn retain(&mut self, keep: impl Fn(&Spot) -> bool) {
        let gone: Vec<Spot> = self.iter().filter(|at| !keep(at)).collect();
        for at in &gone {
            self.remove(at);
        }
    }

    /// Empties it.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The levels it has held a tile on, in order.
    pub fn levels(&self) -> impl Iterator<Item = i32> + '_ {
        self.levels
            .iter()
            .filter(|(_, rows)| rows.iter().flatten().any(|&bits| bits != 0))
            .map(|(&z, _)| z)
            .chain(self.apart.iter().map(|&(_, _, z)| z))
    }

    /// Its tiles, level by level, row by row, then those kept apart.
    pub fn iter(&self) -> impl Iterator<Item = Spot> + '_ {
        self.levels
            .iter()
            .flat_map(|(&z, rows)| {
                rows.iter().enumerate().flat_map(move |(y, words)| {
                    words.iter().enumerate().flat_map(move |(word, &bits)| {
                        (0..64_usize)
                            .filter(move |&bit| bits >> bit & 1 == 1)
                            .map(move |bit| {
                                let x = word.saturating_mul(64).saturating_add(bit);
                                let x = i32::try_from(x).unwrap_or(i32::MAX);
                                (x, i32::try_from(y).unwrap_or(i32::MAX), z)
                            })
                    })
                })
            })
            .chain(self.apart.iter().copied())
    }
}

/// Two sets are equal holding the same tiles, however their rows grew:
/// told at once when their rows are the same, word for word (D-456), as
/// a copy's are.
impl PartialEq for TileSet {
    fn eq(&self, other: &Self) -> bool {
        let alike = || self.levels == other.levels && self.apart == other.apart;
        self.len == other.len && (alike() || self.iter().all(|at| other.contains(&at)))
    }
}

impl Eq for TileSet {}

impl FromIterator<Spot> for TileSet {
    fn from_iter<I: IntoIterator<Item = Spot>>(tiles: I) -> Self {
        let mut set = Self::new();
        set.extend(tiles);
        set
    }
}

impl Extend<Spot> for TileSet {
    fn extend<I: IntoIterator<Item = Spot>>(&mut self, tiles: I) {
        for at in tiles {
            self.insert(at);
        }
    }
}

impl<const N: usize> From<[Spot; N]> for TileSet {
    fn from(tiles: [Spot; N]) -> Self {
        tiles.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::TileSet;
    use std::collections::BTreeSet;

    #[test]
    fn a_tile_set_holds_what_a_sorted_set_holds() {
        let tiles = [
            (3, 1, 0),
            (70, 2, 0),
            (3, 1, 0),
            (5, 9, -2),
            (-1, 4, 1),
            (0, 0, 3),
        ];
        let mut set: TileSet = tiles.into_iter().collect();
        let mut sorted: BTreeSet<_> = tiles.into_iter().collect();
        assert_eq!(set.len(), sorted.len());
        assert!(set.contains(&(70, 2, 0)) && set.contains(&(-1, 4, 1)));
        assert!(!set.contains(&(70, 2, 1)) && !set.contains(&(-2, 4, 1)));
        assert!(set.remove(&(3, 1, 0)) && !set.remove(&(3, 1, 0)));
        assert!(set.remove(&(-1, 4, 1)) && !set.remove(&(9, 9, 9)));
        sorted.remove(&(3, 1, 0));
        sorted.remove(&(-1, 4, 1));
        let held: BTreeSet<_> = set.iter().collect();
        assert_eq!(held, sorted);
        assert_eq!(set.len(), 3);
        assert_eq!(set.levels().collect::<Vec<_>>(), vec![-2, 0, 3]);
        assert_eq!(set, TileSet::from([(70, 2, 0), (5, 9, -2), (0, 0, 3)]));
        set.retain(|&(x, ..)| x < 10);
        assert_eq!(set.len(), 2);
        set.clear();
        assert!(set.is_empty());
    }
}

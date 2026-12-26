//! The colony's stockpiles (D-128, D-493): each tile the plan marks of the
//! sort of thing its pile is kept for, or of any, holding one thing or one
//! stack; or, with a bin or a barrel set on it, as many as that has room
//! for. What lies on such a tile lies in the bin, and is found, taken and
//! eaten as anything lying loose. The haulers and the plan ask the same of
//! it: where a thing of a kind goes, and what has nowhere to go.

use super::*;

/// A tile of a stockpile and what lies on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PileTile {
    pub at: Spot,
    /// The sort it is kept for, one more than its number; nothing, any.
    pub sort: u32,
    /// How many things or stacks a bin or a barrel on it makes room for,
    /// none without.
    pub room: Option<u32>,
    /// The kind of each thing or stack lying there, but the bin.
    pub kinds: Vec<u32>,
}

/// The stockpiles, and what is asked of a thing's kind to put it there.
#[derive(Clone, Debug, Default)]
pub struct Stock {
    tiles: Vec<PileTile>,
    /// Of each kind that has one, its sort, and whether that is liquid.
    sorts: BTreeMap<u32, (u32, bool)>,
    /// Of each kind of bin or barrel, its room, and whether for liquids.
    stows: BTreeMap<u32, (u32, bool)>,
    /// The liquid sorts, each one more than its number.
    liquid: BTreeSet<u32>,
}

impl Stock {
    /// The stockpiles of the tiles `piles`, each where and its mark's
    /// `what`, the first to be filled first, with the things `loose`
    /// lying about, each where and of what kind; each kind's sort and
    /// room as its entity in the catalogue says, by `kind`.
    pub fn new(
        piles: &[(Spot, u32)],
        loose: impl Iterator<Item = (Spot, u32)>,
        (kind, sort, stows): (ColumnRef<'_>, ColumnRef<'_>, ColumnRef<'_>),
    ) -> Self {
        let mut stock = Self::default();
        for (slot, words) in entries(kind) {
            let number = Kind::read(words).number;
            if let Some(sort) = sort.get(slot).map(Sort::read) {
                stock.sorts.insert(number, (sort.number, sort.liquid));
                if sort.liquid {
                    stock.liquid.insert(sort.number.saturating_add(1));
                }
            }
            if let Some(stows) = stows.get(slot).map(Stows::read) {
                stock.stows.insert(number, (stows.room, stows.liquid));
            }
        }
        stock.tiles = piles
            .iter()
            .map(|&(at, sort)| PileTile {
                at,
                sort,
                room: None,
                kinds: Vec::new(),
            })
            .collect();
        let place: BTreeMap<Spot, usize> = piles
            .iter()
            .enumerate()
            .map(|(index, &(at, _))| (at, index))
            .collect();
        for (at, kind) in loose {
            let Some(tile) = place.get(&at).and_then(|&index| stock.tiles.get_mut(index)) else {
                continue;
            };
            match stock.stows.get(&kind) {
                Some(&(room, _)) if tile.room.is_none() => tile.room = Some(room),
                _ => tile.kinds.push(kind),
            }
        }
        stock
    }

    /// Whether `kind` is a bin or a barrel, to be set on a stockpile.
    pub fn stows(&self, kind: u32) -> bool {
        self.stows.contains_key(&kind)
    }

    /// The sort of `kind`, one more than its number, as a mark says it;
    /// nothing, of none.
    pub fn sort(&self, kind: u32) -> u32 {
        self.sorts
            .get(&kind)
            .map_or(0, |&(sort, _)| sort.saturating_add(1))
    }

    /// The tile at `at`, if it is a stockpile's.
    pub fn tile(&self, at: Spot) -> Option<&PileTile> {
        self.tiles.iter().find(|tile| tile.at == at)
    }

    /// Whether a thing of `kind`, joining its like if it `stacks`, has a
    /// place on `tile`.
    fn takes(tile: &PileTile, kind: u32, stacks: bool) -> bool {
        let joins = stacks && tile.kinds.contains(&kind);
        let held = u32::try_from(tile.kinds.len()).unwrap_or(u32::MAX);
        let bare = joins && tile.kinds.iter().all(|&other| other == kind);
        tile.room
            .map_or(held == 0 || bare, |room| joins || held < room)
    }

    /// Where a thing of `kind` goes: on a tile kept for its sort before one
    /// for any; there onto its like, if it `stacks`, then into a bin with
    /// room, then onto a bare tile. Before, it went on the first tile
    /// free, a heap of the same beside it or not: twelve tiles held salt.
    /// A bin goes onto the fullest tile of a pile it is for without one.
    pub fn place(&self, kind: u32, stacks: bool) -> Option<Spot> {
        if let Some(&(_, liquid)) = self.stows.get(&kind) {
            return self
                .bare(liquid)
                .max_by_key(|&(index, tile)| (tile.kinds.len(), std::cmp::Reverse(index)))
                .map(|(_, tile)| tile.at);
        }
        let sort = self.sort(kind);
        self.tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| tile.sort == 0 || tile.sort == sort)
            .filter(|(_, tile)| Self::takes(tile, kind, stacks))
            .min_by_key(|&(index, tile)| {
                (
                    tile.sort == 0,
                    !(stacks && tile.kinds.contains(&kind)),
                    tile.room.is_none(),
                    index,
                )
            })
            .map(|(_, tile)| tile.at)
    }

    /// The tiles kept for a sort, `liquid` or not, with no bin nor barrel.
    fn bare(&self, liquid: bool) -> impl Iterator<Item = (usize, &PileTile)> {
        self.tiles.iter().enumerate().filter(move |(_, tile)| {
            tile.sort != 0 && tile.room.is_none() && self.liquid.contains(&tile.sort) == liquid
        })
    }

    /// How many bins or barrels, as `kind` is, the stockpiles want: one for
    /// each tile in use without.
    pub fn wanted(&self, kind: u32) -> u32 {
        self.stows.get(&kind).map_or(0, |&(_, liquid)| {
            let used = self.bare(liquid).filter(|(_, tile)| !tile.kinds.is_empty());
            u32::try_from(used.count()).unwrap_or(u32::MAX)
        })
    }

    /// How many bins or barrels, as `kind` is, the colony has toward what the
    /// stockpiles want, `unset` of them on no tile yet: as good as no end of
    /// them, while none is wanted.
    pub fn had(&self, kind: u32, unset: u32) -> u32 {
        if self.wanted(kind) == 0 {
            u32::MAX
        } else {
            unset
        }
    }

    /// Whether what is on the tile at `at`, of `kind`, would lie better
    /// elsewhere: on a tile for any while one for its sort has room.
    pub fn misplaced(&self, at: Spot, kind: u32, stacks: bool) -> bool {
        let there = self.tile(at).filter(|tile| tile.sort == 0);
        there.is_some()
            && self
                .place(kind, stacks)
                .and_then(|to| self.tile(to))
                .is_some_and(|to| to.sort != 0)
    }

    /// Whether any of `lying`, on no stockpile, has nowhere to go at all.
    pub fn full(&self, lying: &[(Spot, u32)], stacks: impl Fn(u32) -> bool) -> bool {
        let kinds: BTreeSet<u32> = lying
            .iter()
            .filter(|&&(at, kind)| self.tile(at).is_none() && !self.stows(kind))
            .map(|&(_, kind)| kind)
            .collect();
        kinds
            .into_iter()
            .any(|kind| self.place(kind, stacks(kind)).is_none())
    }

    /// The sort most of `lying`, things to be stocked, each where and of
    /// what kind, has nowhere to go for: `least` of them at least, on no
    /// tile kept for their sort, and none there with room; nor while a
    /// tile kept for it has no bin yet, which makes more room than another
    /// pile. One more than its number.
    pub fn lacking(
        &self,
        lying: &[(Spot, u32)],
        stacks: impl Fn(u32) -> bool,
        least: usize,
    ) -> Option<u32> {
        let mut without: BTreeMap<u32, usize> = BTreeMap::new();
        let mut room: BTreeMap<u32, bool> = BTreeMap::new();
        let bare = self.tiles.iter().filter(|tile| tile.room.is_none());
        let unpacked: BTreeSet<u32> = bare.map(|tile| tile.sort).collect();
        for &(at, kind) in lying {
            let sort = self.sort(kind);
            let settled = self.tile(at).is_some_and(|tile| tile.sort == sort);
            if sort == 0 || self.stows(kind) || settled || unpacked.contains(&sort) {
                continue;
            }
            let has = *room.entry(kind).or_insert_with(|| {
                self.place(kind, stacks(kind))
                    .and_then(|to| self.tile(to))
                    .is_some_and(|to| to.sort == sort)
            });
            if !has {
                let count = without.entry(sort).or_default();
                *count = count.saturating_add(1);
            }
        }
        without
            .into_iter()
            .filter(|&(_, count)| count >= least.max(1))
            .max_by_key(|&(sort, count)| (count, std::cmp::Reverse(sort)))
            .map(|(sort, _)| sort)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    const STONE: u32 = 6;
    const SALT: u32 = 24;
    const ALE: u32 = 17;
    const BIN: u32 = 90;
    const BARREL: u32 = 91;

    /// Stockpiles of `piles`, with `loose` lying: stone and salt of sort 0,
    /// ale of sort 1, liquid; a bin of room for two, a barrel for three.
    fn stock(piles: &[(Spot, u32)], loose: &[(Spot, u32)]) -> Stock {
        let place = |&(at, sort): &(Spot, u32)| PileTile {
            at,
            sort,
            room: None,
            kinds: Vec::new(),
        };
        let mut stock = Stock {
            tiles: piles.iter().map(place).collect(),
            sorts: BTreeMap::from([(STONE, (0, false)), (SALT, (0, false)), (ALE, (1, true))]),
            stows: BTreeMap::from([(BIN, (2, false)), (BARREL, (3, true))]),
            liquid: BTreeSet::from([2]),
        };
        for &(at, kind) in loose {
            let tile = stock.tiles.iter_mut().find(|tile| tile.at == at).unwrap();
            match stock.stows.get(&kind) {
                Some(&(room, _)) => tile.room = Some(room),
                None => tile.kinds.push(kind),
            }
        }
        stock
    }

    const A: Spot = (0, 0, 1);
    const B: Spot = (1, 0, 1);
    const C: Spot = (2, 0, 1);

    #[test]
    fn the_catalogue_says_each_kinds_sort_and_what_a_bin_has_room_for() {
        // Kinds on entities 1 to 4: a stone, a bin, an ale, and one of no
        // sort; a bin, two stones and an ale on a tile for stone, two bins
        // on it as one and a thing.
        let kind = |number: u32| {
            let kind = Kind {
                number,
                ..Kind::default()
            };
            kind.to_words()
        };
        let sort = |number: u32, liquid: bool| Sort { number, liquid }.to_words();
        let column = |rows: &[(u32, Vec<u32>)], words: usize| {
            let rows: Vec<(u32, &[u32])> = rows.iter().map(|(at, row)| (*at, &row[..])).collect();
            antwika_test_kit::column(u32::try_from(words).unwrap(), &rows)
        };
        let kinds = column(
            &[
                (1, kind(STONE)),
                (2, kind(BIN)),
                (3, kind(ALE)),
                (4, kind(77)),
            ],
            Kind::WORDS,
        );
        let sorts = column(&[(1, sort(0, false)), (3, sort(1, true))], Sort::WORDS);
        let stows = Stows {
            room: 2,
            liquid: false,
        };
        let stows = column(&[(2, stows.to_words())], Stows::WORDS);
        let loose = [(A, BIN), (A, STONE), (A, BIN), (B, STONE)];
        let stock = Stock::new(
            &[(A, 1), (C, 2)],
            loose.into_iter(),
            (kinds.view(), sorts.view(), stows.view()),
        );
        let tile = stock.tile(A).unwrap();
        assert_eq!((tile.room, tile.kinds.clone()), (Some(2), vec![STONE, BIN]));
        assert_eq!(
            (stock.sort(STONE), stock.sort(ALE), stock.sort(77)),
            (1, 2, 0)
        );
        assert_eq!(stock.place(ALE, false), Some(C));
        // Nothing wants a pile where there is room yet.
        let binned = stock.tile(C).is_some();
        assert!(binned && stock.lacking(&[(B, STONE)], |_| true, 1).is_none());
    }

    #[test]
    fn a_thing_goes_to_its_sorts_pile_onto_its_like_then_into_a_bin() {
        // A bare tile for any, and two for stone.
        let piles = [(A, 0), (B, 1), (C, 1)];
        assert_eq!(stock(&piles, &[]).place(STONE, true), Some(B), "its sort's");
        assert_eq!(stock(&piles, &[]).place(ALE, false), Some(A), "any's");
        // Onto its like, not the bare tile before it; one that does not
        // stack takes a tile of its own.
        let lying = stock(&piles, &[(C, STONE)]);
        assert_eq!(lying.place(STONE, true), Some(C));
        assert_eq!(lying.place(STONE, false), Some(B));
        assert_eq!(lying.place(SALT, true), Some(B));
        // Both taken by others: the one for any. With a bin on one, in it,
        // till it is full.
        let full = [(B, STONE), (C, STONE)];
        assert_eq!(stock(&piles, &full).place(SALT, true), Some(A));
        let binned = [(B, STONE), (C, STONE), (C, BIN)];
        assert_eq!(stock(&piles, &binned).place(SALT, true), Some(C));
        let packed = [(B, STONE), (C, STONE), (C, BIN), (C, SALT)];
        assert_eq!(stock(&piles[1..], &packed).place(ALE, false), None);
        assert_eq!(stock(&piles[1..], &packed).place(SALT, true), Some(C));
        assert_eq!(stock(&piles[1..], &packed).place(SALT, false), None);
    }

    #[test]
    fn a_bin_goes_on_the_fullest_tile_and_a_barrel_only_among_drinks() {
        let piles = [(A, 1), (B, 1), (C, 2)];
        let lying = stock(&piles, &[(B, STONE), (C, ALE)]);
        assert!(lying.stows(BIN) && !lying.stows(STONE));
        assert_eq!(lying.place(BIN, false), Some(B));
        assert_eq!(lying.place(BARREL, false), Some(C));
        assert_eq!((lying.wanted(BIN), lying.wanted(BARREL)), (1, 1));
        assert_eq!(lying.wanted(STONE), 0);
        assert_eq!((lying.had(BIN, 1), lying.had(STONE, 1)), (1, u32::MAX));
        let set = stock(&piles, &[(B, STONE), (B, BIN), (C, BARREL)]);
        assert_eq!(set.place(BIN, false), Some(A));
        assert_eq!(set.place(BARREL, false), None);
        assert_eq!(set.wanted(BIN), 0);
    }

    #[test]
    fn what_has_no_place_of_its_sort_asks_for_a_pile() {
        let piles = [(A, 0), (B, 1)];
        let none = |_: u32| false;
        let far = |x: i32| (x, 9, 1);
        // Two stones about and one tile for them: it has room yet.
        let lying = [(far(1), STONE), (far(2), STONE)];
        assert_eq!(stock(&piles, &[]).lacking(&lying, none, 1), None);
        // Taken: two have nowhere, but not three; nor is one lying where it
        // belongs, a bin, or a kind of no sort counted.
        let taken = stock(&piles, &[(B, SALT)]);
        assert_eq!(taken.lacking(&lying, none, 1), None, "no bin on it yet");
        let taken = stock(&piles, &[(B, SALT), (B, SALT), (B, BIN)]);
        assert_eq!(taken.lacking(&lying, none, 2), Some(1));
        assert_eq!(taken.lacking(&lying, none, 3), None);
        let other = [(B, STONE), (far(3), BIN), (far(4), 77)];
        assert_eq!(taken.lacking(&other, none, 1), None);
        // On the tile for any it is misplaced, once its own has room.
        let mixed = stock(&piles, &[(A, STONE)]);
        assert!(mixed.misplaced(A, STONE, false));
        assert!(!mixed.misplaced(B, STONE, false));
        assert!(!stock(&piles, &[(A, STONE), (B, SALT)]).misplaced(A, STONE, false));
        assert_eq!(mixed.tile(far(1)), None);
        // Full only once a thing off it has not even a tile for any.
        assert!(!taken.full(&lying, none));
        let both = stock(&piles, &[(A, ALE), (B, SALT)]);
        assert!(both.full(&lying, none));
        assert!(!both.full(&[(A, ALE), (far(3), BIN)], none));
    }
}

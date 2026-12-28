//! How calm a place is to sleep in (D-502): how many pass by it, and how
//! loud the work about it is, as the colony's maps remember (D-245). The
//! architect places beds by it, and moves those out of the noise; a dwarf
//! chooses its bed by it, and sleeps the worse the more of it there is.

use super::*;

/// The noise of the colony: the steps taken on each tile, and the loud
/// workshops with the ticks worked at each.
#[derive(Clone, Debug, Default)]
pub struct Din {
    steps: BTreeMap<Spot, u32>,
    loud: Vec<(Spot, u32)>,
    /// How far a loud workshop is heard, in tiles.
    reach: u32,
}

impl Din {
    /// The noise of `footfall`, and of the loud among the workshops
    /// `shops`, each its number and where, heard `reach` tiles off.
    pub fn new(
        footfall: impl Iterator<Item = Footfall>,
        shops: impl Iterator<Item = (u32, Spot)>,
        reach: u32,
    ) -> Self {
        let mut steps = BTreeMap::new();
        let mut worked = BTreeMap::new();
        for tile in footfall {
            let at = (tile.x, tile.y, tile.z);
            steps.extend((tile.steps > 0).then_some((at, tile.steps)));
            worked.extend((tile.worked > 0).then_some((at, tile.worked)));
        }
        let is_loud = |number: u32| {
            let at = usize::try_from(number).ok();
            at.and_then(|at| content::zones::LOUD.get(at).copied())
                .unwrap_or(false)
        };
        let loud = shops
            .filter(|&(number, _)| is_loud(number))
            .filter_map(|(_, at)| Some((at, *worked.get(&at)?)))
            .collect();
        Self { steps, loud, reach }
    }

    /// The noise of the columns of footfall, workshops and tiles.
    pub fn of(
        (footfall, workshops, tiles): (ColumnRef<'_>, ColumnRef<'_>, ColumnRef<'_>),
        reach: u32,
    ) -> Self {
        let shops = tasks::entries(workshops).filter_map(|(slot, words)| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((Workshop::read(words).number, (tile.x, tile.y, tile.z)))
        });
        let footfall = tasks::entries(footfall).map(|(_, words)| Footfall::read(words));
        Self::new(footfall, shops, reach)
    }

    /// How loud it is at `at`: the steps on the tiles beside it, and the
    /// ticks worked at each loud workshop within hearing, the less the
    /// farther off it is. Not the steps on it: whoever sleeps there.
    pub fn at(&self, at: Spot) -> u32 {
        let passing = plan::square(at, 1)
            .filter(|&tile| tile != at)
            .filter_map(|tile| self.steps.get(&tile))
            .fold(0_u32, |sum, &steps| sum.saturating_add(steps));
        let heard = self.loud.iter().filter(|(shop, _)| shop.2 == at.2);
        let worked = heard.map(|&(shop, worked)| {
            let off = shop.0.abs_diff(at.0).max(shop.1.abs_diff(at.1));
            worked
                .saturating_mul(self.reach.saturating_sub(off))
                .checked_div(self.reach.max(1))
                .unwrap_or(0)
        });
        worked.fold(passing, u32::saturating_add)
    }
}

/// Whether a sleeper at `at` has another so near, `near` tiles, that it
/// would not have there: of `sleepers`, each who and where, one it feels
/// less than `fond` for, as `warmth` says.
pub fn strangers(
    at: Spot,
    sleepers: impl Iterator<Item = (u32, Spot)>,
    warmth: impl Fn(u32) -> i32,
    (near, fond): (u32, i32),
) -> (u32, u32) {
    let close = sleepers.filter(|&(_, other)| {
        other.2 == at.2 && other.0.abs_diff(at.0).max(other.1.abs_diff(at.1)) <= near
    });
    close.fold((0, 0), |(strange, dear), (who, _)| {
        if warmth(who) >= fond {
            (strange, dear.saturating_add(1))
        } else {
            (strange.saturating_add(1), dear)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tread(at: Spot, steps: u32, worked: u32) -> Footfall {
        Footfall {
            x: at.0,
            y: at.1,
            z: at.2,
            steps,
            worked,
            ..Footfall::default()
        }
    }

    #[test]
    fn it_is_loud_where_many_pass_and_near_a_forge_at_work() {
        let footfall = [
            tread((5, 5, 1), 40, 0),
            tread((6, 5, 1), 9, 0),
            tread((20, 5, 1), 0, 800),
            tread((30, 5, 1), 0, 800),
        ];
        let shops = [
            (content::workshops::FORGE, (20, 5, 1)),
            (content::workshops::LOOM, (30, 5, 1)),
        ];
        let din = Din::new(footfall.into_iter(), shops.into_iter(), 8);
        assert_eq!(din.at((5, 6, 1)), 49, "beside those who pass");
        assert_eq!(din.at((6, 5, 1)), 40, "not its own steps");
        assert_eq!(din.at((5, 6, 2)), 0, "another level");
        assert_eq!(din.at((22, 5, 1)), 600, "two tiles from the forge");
        assert_eq!(din.at((28, 5, 1)), 0, "out of hearing, by a quiet loom");
    }

    #[test]
    fn those_asleep_close_by_are_strangers_or_dear() {
        let sleepers = [
            (1, (4, 4, 0)),
            (2, (6, 5, 0)),
            (3, (5, 5, 1)),
            (4, (9, 5, 0)),
        ];
        let warmth = |who: u32| if who == 2 { 300 } else { 0 };
        let count = strangers((5, 5, 0), sleepers.into_iter(), warmth, (2, 100));
        assert_eq!(count, (1, 1));
    }
}

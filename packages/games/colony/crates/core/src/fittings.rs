//! Furniture put where it serves (D-498): what a thing's kind furnishes a
//! place as, and the things set down or hung to stay.

use super::*;
use crate::tasks::entries;

pub use crate::content::fittings::{CHEST, HANGING, MAT, ORNAMENT, SEAT, TABLE};

/// The things fitted, each what it stands as and where: of the columns of
/// those once fitted and of tiles, with the links, those lying loose
/// where they were put still.
pub fn fitted(
    fitted: ColumnRef<'_>,
    tiles: ColumnRef<'_>,
    links: &Links,
) -> BTreeMap<u32, (u32, Spot)> {
    entries(fitted)
        .filter_map(|(slot, words)| {
            let put = Fitted::read(words);
            let tile = Tile::read(tiles.get(slot)?);
            let there = (tile.x, tile.y, tile.z) == (put.x, put.y, put.z)
                && links.of(slot).is_some_and(|link| link.how == LOOSE);
            there.then_some((slot, (put.fitting, (put.x, put.y, put.z))))
        })
        .collect()
}

/// Whether what is fitted as `fitting` is walked over, and leaves its tile
/// to whatever else stands there: a mat on the floor, or what hangs on a
/// wall.
pub fn lies_flat(fitting: u32) -> bool {
    fitting == MAT || fitting == HANGING
}

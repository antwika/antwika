//! A tileset's index file.

use serde::Deserialize;
use std::collections::BTreeMap;

/// One tile: its name and average color, premultiplied sRGB.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TileInfo {
    /// The name rules use.
    pub name: String,
    /// The average color, drawn when the tile is under two pixels.
    pub color: (u8, u8, u8, u8),
    /// The index of the tile drawn alike whose cell of the atlas this one
    /// shares (D-243); its own, at its index, if unset.
    #[serde(default)]
    pub cell: Option<u16>,
    /// Where its picture is in its square, if not all of it: its first and
    /// last column and row of pixels not clear (D-375).
    #[serde(default)]
    pub bounds: Option<(u8, u8, u8, u8)>,
    /// Whether it stands up from the floor, and throws a shadow (D-599).
    #[serde(default)]
    pub stands: bool,
}

/// A tileset: a PNG atlas `columns` tiles wide, and its tiles in index
/// order. Tiles that share a cell with another come after all those with
/// cells of their own (D-243), so the atlas holds the first `cells()`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tileset {
    /// Pixels per tile side.
    pub tile_size: u32,
    /// Tiles per atlas row.
    pub columns: u32,
    /// The atlas image, relative to this file.
    pub image: String,
    /// The tiles; a tile's index is its position.
    pub tiles: Vec<TileInfo>,
    /// Named lists of tiles, for rules that pick a tile by value from
    /// one, so appearances need not list them again.
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
}

impl Tileset {
    /// The index of a named tile: that of the cell it is drawn from,
    /// which is its own or the one it shares (D-243).
    #[must_use]
    pub fn index(&self, name: &str) -> Option<u16> {
        let (index, tile) = self
            .tiles
            .iter()
            .enumerate()
            .find(|(_, tile)| tile.name == name)?;
        tile.cell.or_else(|| u16::try_from(index).ok())
    }

    /// The tiles with a cell of their own in the atlas: those before the
    /// first that shares another's.
    #[must_use]
    pub fn cells(&self) -> &[TileInfo] {
        let own = self
            .tiles
            .iter()
            .position(|tile| tile.cell.is_some())
            .unwrap_or(self.tiles.len());
        &self.tiles[..own]
    }
}

/// Parses a tileset index file.
///
/// # Errors
///
/// Text that is not a tileset index.
pub fn parse_tileset(text: &str) -> Result<Tileset, String> {
    let tileset: Tileset = ron::from_str(text).map_err(|error| error.to_string())?;
    let own = tileset.cells().len();
    for tile in &tileset.tiles[own..] {
        match tile.cell {
            Some(cell) if usize::from(cell) < own => {}
            Some(cell) => {
                return Err(format!(
                    "{}: cell {cell} is not one of the {own} tiles with a cell of their own",
                    tile.name
                ));
            }
            None => {
                return Err(format!(
                    "{}: a tile with a cell of its own after one that shares another's",
                    tile.name
                ));
            }
        }
    }
    Ok(tileset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_game_tileset() {
        let text = include_str!("../tests/data/tiles.ron");
        let tileset = parse_tileset(text).unwrap();
        assert_eq!((tileset.tile_size, tileset.columns), (16, 16));
        assert_eq!(tileset.index("empty"), Some(0));
        assert_eq!(tileset.index("wire-on"), Some(6));
        assert_eq!(tileset.index("nope"), None);
        assert!(tileset.groups.is_empty());
        let grouped = parse_tileset(
            "(tile_size: 1, columns: 1, image: \"\", tiles: [], groups: {\"g\": [\"a\"]})",
        )
        .unwrap();
        assert_eq!(grouped.groups["g"], vec!["a".to_string()]);
        assert!(parse_tileset("(").is_err());
    }

    #[test]
    fn a_tile_drawn_alike_with_another_shares_its_cell() {
        let tile =
            |name: &str, cell: &str| format!("(name: \"{name}\", color: (0, 0, 0, 0){cell})");
        let text = |tiles: &[String]| {
            format!(
                "(tile_size: 1, columns: 1, image: \"\", tiles: [{}])",
                tiles.join(", ")
            )
        };
        let shared = parse_tileset(&text(&[
            tile("empty", ""),
            tile("floor", ""),
            tile("floor-1", ", cell: Some(1)"),
        ]))
        .unwrap();
        assert_eq!(shared.index("floor-1"), Some(1));
        assert_eq!(shared.index("floor"), Some(1));
        assert_eq!(shared.cells().len(), 2);
        // A cell past those of their own, or one of its own after a shared
        // one, is not a tileset.
        assert!(parse_tileset(&text(&[tile("a", ""), tile("b", ", cell: Some(1)")])).is_err());
        assert!(
            parse_tileset(&text(&[
                tile("a", ""),
                tile("b", ", cell: Some(0)"),
                tile("c", "")
            ]))
            .is_err()
        );
    }

    #[test]
    fn the_colony_tileset_stays_within_what_webgl_2_promises() {
        let tileset = parse_tileset(include_str!(
            "../../../games/colony/data/tilesets/colony.ron"
        ))
        .unwrap();
        let rows = u32::try_from(tileset.cells().len())
            .unwrap()
            .div_ceil(tileset.columns);
        // WebGL 2 promises textures of 2,048 a side (D-243): the atlas, and
        // the row of average colors, one a cell.
        assert!(tileset.columns * tileset.tile_size <= 2048);
        assert!(rows * tileset.tile_size <= 2048);
        assert!(tileset.cells().len() <= 2048);
        assert!(tileset.tiles.len() > tileset.cells().len());
    }
}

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
}

/// A tileset: a PNG atlas `columns` tiles wide, and its tiles in index
/// order.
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
    /// The index of a named tile.
    #[must_use]
    pub fn index(&self, name: &str) -> Option<u16> {
        self.tiles
            .iter()
            .position(|tile| tile.name == name)
            .and_then(|index| u16::try_from(index).ok())
    }
}

/// Parses a tileset index file.
///
/// # Errors
///
/// Text that is not a tileset index.
pub fn parse_tileset(text: &str) -> Result<Tileset, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_game_tileset() {
        let text = include_str!("../../../games/logic-gates/data/tilesets/gates.ron");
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
}

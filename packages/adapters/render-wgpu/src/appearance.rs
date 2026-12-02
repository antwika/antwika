//! How a game's entities look: the appearance file.

use serde::Deserialize;

/// One rule: entities with `component` are drawn with `off` while
/// `field` is zero and `on` otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TileRule {
    /// The component that selects the rule.
    pub component: String,
    /// The field whose level picks the tile; empty for a marker, which is
    /// always drawn with `on`.
    pub field: String,
    /// The tile while the field is zero.
    #[serde(default)]
    pub off: String,
    /// The tile otherwise.
    #[serde(default)]
    pub on: String,
    /// The tile for each value of the field, in place of `off` and `on`:
    /// value 0 draws the first, and values past the end the last. Only in
    /// a dynamic appearance.
    #[serde(default)]
    pub values: Vec<String>,
    /// A group of the tileset to take `values` from, instead of listing
    /// them.
    #[serde(default)]
    pub group: String,
    /// Tiles across and down the entity covers, from its position; only
    /// in a dynamic appearance. One tile if unset.
    #[serde(default)]
    pub size: Option<(u32, u32)>,
}

/// Ground drawn from bits (D-84): every entity with `component`, which has
/// a chunk's `cx`, `cy` and `z` and its sixteen rows from `row0` on, is
/// drawn with `tile` on each tile whose bit is set.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TerrainRule {
    /// The component with the bits.
    pub component: String,
    /// The tile a set bit is drawn with.
    pub tile: String,
}

/// A component field that names a signal's source.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SourceField {
    /// The component.
    pub component: String,
    /// Its entity field.
    pub field: String,
}

/// How wires are drawn: from every source field's entity to the entity
/// holding the field.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WireRule {
    /// The fields that name sources.
    pub sources: Vec<SourceField>,
    /// The tile while the source is low.
    pub off: String,
    /// The tile while it is high.
    pub on: String,
}

/// The appearance file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Appearance {
    /// The component with `x` and `y`, in tiles.
    pub position: String,
    /// The tileset index, relative to this file.
    pub tileset: String,
    /// Tile rules, first match wins.
    pub tiles: Vec<TileRule>,
    /// Ground drawn from bits, under everything else, first listed on
    /// top; only in a dynamic appearance.
    #[serde(default)]
    pub terrain: Vec<TerrainRule>,
    /// Wires, if drawn.
    #[serde(default)]
    pub wires: Option<WireRule>,
    /// The background color, sRGB.
    pub background: (u8, u8, u8),
    /// Whether entities move, spawn and despawn: then every frame redraws
    /// them from their positions, and wires are not drawn.
    #[serde(default)]
    pub dynamic: bool,
    /// The tiles drawn: left, top, across, down. Computed from the first
    /// state if unset.
    #[serde(default)]
    pub bounds: Option<(i32, i32, u32, u32)>,
}

/// Parses an appearance file.
///
/// # Errors
///
/// Text that is not an appearance file.
pub fn parse_appearance(text: &str) -> Result<Appearance, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_game_appearance() {
        let text = include_str!("../../../games/logic-gates/data/appearance.ron");
        let appearance = parse_appearance(text).unwrap();
        assert_eq!(appearance.position, "Position");
        assert_eq!(appearance.tiles[0].on, "nand-on");
        assert_eq!(appearance.wires.unwrap().sources.len(), 3);
        assert!(parse_appearance("(").is_err());
    }
}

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

/// How a character sheet shows what an entity is (D-93): what a click
/// can pick, how things are named, and the sheet's sections.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Inspect {
    /// The components that make an entity worth picking.
    pub select: Vec<String>,
    /// How entities are named: the first that fits names it.
    #[serde(default)]
    pub names: Vec<Naming>,
    /// The sheet, section by section.
    pub sections: Vec<Section>,
    /// How things hang from one another, for parts and what is held.
    #[serde(default)]
    pub links: Links,
}

/// How things hang from one another (D-76): a component naming what a
/// thing hangs from in `to` and how in `how`, as a part, held, or
/// inside. Games' Attached, by default.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Links {
    /// The component.
    pub component: String,
    /// The field naming what it hangs from.
    pub to: String,
    /// The field saying how.
    pub how: String,
    /// How a part hangs from its body.
    pub part: u32,
    /// How a thing hangs from what holds it.
    pub held: u32,
    /// How a thing hangs from what it is inside.
    pub inside: u32,
}

impl Default for Links {
    fn default() -> Self {
        Self {
            component: "Attached".into(),
            to: "to".into(),
            how: "how".into(),
            part: 1,
            held: 2,
            inside: 3,
        }
    }
}

/// One way of naming an entity: those with `component` are called
/// `name`, or, if `values` are listed, the value of `field` picks one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Naming {
    /// The component.
    pub component: String,
    /// The field whose value picks from `values`.
    #[serde(default)]
    pub field: String,
    /// Names by the field's value; past the end, the last.
    #[serde(default)]
    pub values: Vec<String>,
    /// The name, when no values are listed.
    #[serde(default)]
    pub name: String,
}

/// A field shown: its value, a word for it from `values` if listed, or
/// the name of the entity it names; then `then`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Field {
    /// The field.
    pub field: String,
    /// Words by value; past the end, the last.
    #[serde(default)]
    pub values: Vec<String>,
    /// What follows it.
    #[serde(default)]
    pub then: String,
}

/// A line of an entity's own: `label`, then fields of `component`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Row {
    /// What the line is.
    pub label: String,
    /// The component.
    pub component: String,
    /// Its fields shown.
    pub fields: Vec<Field>,
}

/// What a section lists.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Rows {
    /// Lines of the entity's own components.
    Fields(Vec<Row>),
    /// Each of its parts with `component`, by name, with those fields;
    /// if `less` names two fields, only those whose first is less than
    /// the second, as health below its most.
    Parts {
        /// The component a part must have to be listed.
        component: String,
        /// Its fields shown.
        fields: Vec<Field>,
        /// Two fields: only parts with the first less than the second.
        #[serde(default)]
        less: Option<(String, String)>,
    },
    /// What its parts hold, and what is inside that.
    Held,
    /// Each entity whose `component` names it in the field `by`, newest
    /// first by the field `newest` if named, at most `last` if not 0.
    Refers {
        /// The component.
        component: String,
        /// The field that names the entity.
        by: String,
        /// The fields shown.
        fields: Vec<Field>,
        /// The field to list them by, highest first.
        #[serde(default)]
        newest: String,
        /// How many to list at most; all if 0.
        #[serde(default)]
        last: usize,
    },
}

/// One section of a character sheet.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Section {
    /// Its heading.
    pub title: String,
    /// What it lists.
    pub rows: Rows,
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
    /// The character sheet, if things can be picked and looked at.
    #[serde(default)]
    pub inspect: Option<Inspect>,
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

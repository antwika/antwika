//! The land above in the colours of the season (D-662): of the tiles an
//! appearance names, the grass and the trees, what is green turns, and snow
//! lies on it, by the atlas painted over and no tile drawn anew.

use crate::Image;
use crate::tileset::Tileset;
use antwika_domain::world::World;
use serde::Deserialize;

/// How many tiles are painted over a frame, as a season comes: few enough that
/// no frame is late for it.
const A_FRAME: usize = 24;

/// The seasons of an appearance.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Seasons {
    /// The component that says which it is, its field for that, and the one for
    /// how much of it has come, in hundredths.
    pub component: String,
    /// The season's number.
    pub number: String,
    /// How much of it has come.
    pub come: String,
    /// The tiles whose names begin so, and what each season makes of them.
    pub tiles: Vec<(String, Vec<Tint>)>,
}

/// What a season makes of a tile's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Tint {
    /// The colour they turn to.
    pub to: (u8, u8, u8),
    /// How far what is green turns to it, in hundredths.
    pub greens: u8,
    /// How far all the rest does.
    pub all: u8,
    /// How little of what is light and dark in it is left, in hundredths: snow
    /// lies evenly.
    pub even: u8,
}

/// Of `Tint`, how far between `a` and `b` in `come` hundredths.
fn between(a: f32, b: f32, come: f32) -> f32 {
    a + (b - a) * come
}

/// What `tint` makes of `color`.
fn turned(color: [f32; 3], tint: Tint) -> [f32; 3] {
    let [red, green, blue] = color;
    let green_of_it = ((green - red.max(blue)) / green.max(1.0) * 5.0).clamp(0.0, 1.0);
    let share = (green_of_it * f32::from(tint.greens)).max(f32::from(tint.all)) / 100.0;
    let light = (red * 0.3 + green * 0.59 + blue * 0.11) / 128.0;
    let light = between(light, 1.0, f32::from(tint.even) / 100.0);
    let to = [tint.to.0, tint.to.1, tint.to.2].map(|to| f32::from(to) * light);
    [0, 1, 2].map(|at| between(color[at], to[at], share))
}

/// A tile to be painted anew: its cell of the atlas, and its pixels.
pub type Painted = (u16, Vec<u8>);

/// The tiles that turn with the seasons, as they were painted, and how much of
/// which season they show.
#[derive(Clone, Debug, Default)]
pub struct Turning {
    seasons: Option<Seasons>,
    tiles: Vec<(u16, usize, Vec<u8>)>,
    shown: Option<(u32, u32)>,
    due: usize,
}

impl Turning {
    /// Those of `seasons` among `tileset`, as `atlas` has them.
    #[must_use]
    pub fn new(seasons: Option<&Seasons>, tileset: &Tileset, atlas: &Image) -> Self {
        let Some(seasons) = seasons else {
            return Self::default();
        };
        let side = tileset.tile_size;
        let mut tiles: Vec<(u16, usize, Vec<u8>)> = Vec::new();
        for (cell, tile) in (0_u16..).zip(tileset.cells()) {
            let of = seasons
                .tiles
                .iter()
                .position(|(start, _)| tile.name.starts_with(start.as_str()));
            if let Some(of) = of {
                let (x, y) = corner(cell, tileset.columns, side);
                let pixels = (0..side * side)
                    .flat_map(|at| atlas.pixel(x + at % side, y + at / side))
                    .collect();
                tiles.push((cell, of, pixels));
            }
        }
        Self {
            seasons: Some(seasons.clone()),
            tiles,
            shown: None,
            due: 0,
        }
    }

    /// The tiles to paint over now, so that what is seen is as the season of
    /// `world`: a few at a time, if `slowly`.
    pub fn turn(&mut self, world: &World, slowly: bool) -> Vec<Painted> {
        let Some(seasons) = &self.seasons else {
            return Vec::new();
        };
        let word = |field: &str| {
            let id = world.component_id(&seasons.component)?;
            let schema = world.schemas().get(usize::try_from(id).ok()?)?;
            let (at, _) = schema.field(field)?;
            let values = world.set(id)?.values();
            values.get(usize::try_from(at).ok()?).copied()
        };
        let Some(now) = word(&seasons.number).zip(word(&seasons.come)) else {
            return Vec::new();
        };
        if self.shown != Some(now) && self.due == 0 {
            self.shown = Some(now);
            self.due = self.tiles.len();
        }
        let Some((number, come)) = self.shown else {
            return Vec::new();
        };
        let many = if slowly { A_FRAME } else { self.due };
        let from = self.tiles.len() - self.due;
        self.due = self.due.saturating_sub(many);
        let to = self.tiles.len() - self.due;
        self.tiles[from..to]
            .iter()
            .map(|(cell, of, pixels)| {
                let tints = &seasons.tiles[*of].1;
                let tint = |back: usize| {
                    let count = tints.len().max(1);
                    let at = (number as usize + count - back) % count;
                    tints.get(at).copied().unwrap_or_default()
                };
                let (was, is) = (tint(1), tint(0));
                let share = come as f32 / 100.0;
                let painted = pixels.as_chunks::<4>().0.iter().flat_map(|pixel| {
                    let color = [pixel[0], pixel[1], pixel[2]].map(f32::from);
                    let (before, after) = (turned(color, was), turned(color, is));
                    let of = |at: usize| between(before[at], after[at], share).clamp(0.0, 255.0);
                    [of(0) as u8, of(1) as u8, of(2) as u8, pixel[3]]
                });
                (*cell, painted.collect())
            })
            .collect()
    }

    /// `atlas` in the season of `world`.
    #[must_use]
    pub fn whole(mut self, world: &World, tileset: &Tileset, mut atlas: Image) -> Image {
        let side = tileset.tile_size;
        for (cell, pixels) in self.turn(world, false) {
            let (x, y) = corner(cell, tileset.columns, side);
            for (row, line) in (0_u32..).zip(pixels.chunks((side * 4) as usize)) {
                let start = (((y + row) * atlas.width + x) * 4) as usize;
                atlas.rgba[start..start + line.len()].copy_from_slice(line);
            }
        }
        atlas
    }
}

/// Where a cell of an atlas `columns` wide begins, its cells `side` across.
#[must_use]
pub fn corner(cell: u16, columns: u32, side: u32) -> (u32, u32) {
    let cell = u32::from(cell);
    (cell % columns * side, cell / columns * side)
}

/// The colour of a tile from far off: of its pixels, as solid as they are.
#[must_use]
pub fn average(pixels: &[u8]) -> [u8; 4] {
    let pixels = pixels.as_chunks::<4>().0;
    let sum = pixels.iter().fold([0_u32; 4], |sum, pixel| {
        let solid = u32::from(pixel[3]);
        let of = |at: usize| sum[at] + u32::from(pixel[at]) * solid / 255;
        [of(0), of(1), of(2), sum[3] + solid]
    });
    let many = u32::try_from(pixels.len()).unwrap_or(1).max(1);
    sum.map(|sum| u8::try_from(sum / many).unwrap_or(u8::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tileset::parse_tileset;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};

    const GRASS: [u8; 4] = [100, 145, 80, 255];
    const BARK: [u8; 4] = [120, 90, 60, 255];
    const SNOW: (u8, u8, u8) = (230, 235, 245);

    /// A world in `number`, so much of it `come`; of none, no season at all.
    fn world(season: Option<(u32, u32)>) -> World {
        let field = |name: &str| FieldSchema {
            name: name.into(),
            kind: FieldKind::U32,
            merge: None,
            conserved: false,
        };
        let schema = ComponentSchema {
            name: "Season".into(),
            version: 1,
            fields: ["number", "come"].map(field).to_vec(),
        };
        let mut world = World::new(vec![schema], 0).unwrap();
        let id = world.component_id("Season").unwrap();
        if let Some((number, come)) = season {
            world.spawn(vec![(id, vec![number, come])]).unwrap();
        }
        world
    }

    fn turning() -> (Turning, Tileset, Image) {
        let tiles = r#"(tile_size: 1, columns: 2, image: "", tiles: [
            (name: "empty", color: (0, 0, 0, 0)), (name: "grass-0", color: (0, 0, 0, 0)),
            (name: "stone", color: (0, 0, 0, 0)), (name: "grass-1", color: (0, 0, 0, 0)),
        ])"#;
        let tileset = parse_tileset(tiles).unwrap();
        let atlas = Image {
            width: 2,
            height: 2,
            rgba: [[0; 4], GRASS, GRASS, BARK].concat(),
        };
        let snow = Tint {
            to: SNOW,
            greens: 100,
            all: 0,
            even: 100,
        };
        let seasons = Seasons {
            component: "Season".into(),
            number: "number".into(),
            come: "come".into(),
            tiles: vec![("grass-".into(), vec![Tint::default(), snow])],
        };
        let turning = Turning::new(Some(&seasons), &tileset, &atlas);
        (turning, tileset, atlas)
    }

    #[test]
    fn what_is_green_of_the_tiles_named_turns_as_the_season_comes() {
        let (turning, tileset, atlas) = turning();
        let seen = |season| {
            let painted = turning
                .clone()
                .whole(&world(season), &tileset, atlas.clone());
            painted.rgba.as_chunks::<4>().0.to_vec()
        };
        // None, and a season that changes nothing.
        assert_eq!(seen(None).concat(), atlas.rgba);
        assert_eq!(seen(Some((0, 100))).concat(), atlas.rgba);
        // Snow on the grass, not on the bark nor on a tile not named.
        let white = [SNOW.0, SNOW.1, SNOW.2, 255];
        assert_eq!(seen(Some((1, 100))), [[0; 4], white, GRASS, BARK]);
        // Half come, half way; and it melts as the next comes.
        let half = [165, 190, 162, 255];
        assert_eq!(
            (seen(Some((1, 50)))[1], seen(Some((2, 50)))[1]),
            (half, half)
        );
    }

    #[test]
    fn a_tile_is_painted_over_once_for_each_step_of_a_season() {
        let (mut turning, ..) = turning();
        let winter = world(Some((1, 100)));
        assert_eq!(turning.turn(&winter, true).len(), 2);
        assert!(turning.turn(&winter, true).is_empty());
        let without = Turning::new(None, &turning_tiles(), &blank()).turn(&winter, true);
        assert!(without.is_empty());
    }

    fn turning_tiles() -> Tileset {
        turning().1
    }

    fn blank() -> Image {
        turning().2
    }

    #[test]
    fn from_far_a_tile_is_what_its_pixels_come_to() {
        let pixels = [[200, 100, 0, 255], [0, 0, 0, 0]].concat();
        assert_eq!(average(&pixels), [100, 50, 0, 127]);
    }
}

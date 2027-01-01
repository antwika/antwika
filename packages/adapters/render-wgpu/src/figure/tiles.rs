//! Tiles of models (D-596): what lies, stands and is dug in the world is modelled
//! as the creatures are, and painted by the same painter into the sheets of the
//! game's art, in the steps of their palette's ramps. This is done once, as art is
//! made (`examples/tiles.rs`), and not as the game runs.

use super::paint::{Canvas, Paint, Shade};
use super::sheet::{Form, ISOMETRIC, Place, added, bright, seen};
use serde::Deserialize;
use std::collections::BTreeMap;

/// How opaque a shadow is, and how far it falls: to the right, and toward the
/// viewer, of what is so high; and how high at the most.
const SHADOW: u8 = 102;
const FALLS: (f32, f32) = (0.34, 0.1);
const HIGH: f32 = 9.0;
const LOW: Place = (1.6, 1.6, 0.0);
/// Where in its cell a thing stands, by share of its height.
const GROUND: f32 = 0.875;

/// The sprites of each sheet, each by its name.
pub type Sheets = BTreeMap<String, BTreeMap<String, Sprite>>;

/// A sprite: how many cells across and down its picture is, and what is in it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Sprite {
    #[serde(default = "one")]
    pub cells: (u8, u8),
    /// Whether what reaches over an edge comes in at the other, as ground does.
    #[serde(default)]
    pub wraps: bool,
    pub parts: Vec<Part>,
}

fn one() -> (u8, u8) {
    (1, 1)
}

/// A thing in it: where it stands, from the middle; what it is made of.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Part {
    pub at: Place,
    /// Whether it is seen from straight above, as the ground is.
    pub above: bool,
    /// Whether it is painted to the pixel as it is, with no line about it.
    pub plain: bool,
    /// Whether it casts no shadow, as what hangs; what is plain casts none either.
    pub floats: bool,
    pub coats: Vec<Coat>,
}

/// Some of it that is of one colour.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Coat {
    pub form: Form,
    /// A ramp of the palette, with `-` or `+` after it a step down or up; or `ink`,
    /// or `glint`.
    pub ramp: String,
    #[serde(default)]
    pub shade: Shade,
    /// How opaque it is, of 255, if plain.
    #[serde(default = "whole")]
    pub clear: u8,
}

fn whole() -> u8 {
    255
}

/// A pixel: the number of its ramp, the step, and how opaque it is, none if 0.
pub type Step = (u8, u8, u8);

/// The numbers of ink and of a glint among the ramps.
pub const INK: u8 = 255;
pub const GLINT: u8 = 254;

/// `sprite` as a picture, its cells `size` pixels a side: its pixels by rows.
/// `ramps` tells a ramp's number and its last step by its name.
///
/// # Errors
///
/// A colour the palette has not.
pub fn painted(
    sprite: &Sprite,
    size: u8,
    ramps: &dyn Fn(&str) -> Option<(u8, u8)>,
) -> Result<Vec<Step>, String> {
    let (wide, high) = (
        i32::from(sprite.cells.0) * i32::from(size),
        i32::from(sprite.cells.1) * i32::from(size),
    );
    let side = wide.max(high);
    let mut all: Vec<Step> = vec![(0, 0, 0); (side * side) as usize];
    // The ground first, what lies on it, and then from the farthest to the nearest.
    let mut parts: Vec<&Part> = sprite.parts.iter().collect();
    parts.sort_by(|a, b| {
        let lies = |part: &Part| match (part.above, part.plain) {
            (true, true) => 0,
            (true, false) => 1,
            _ => 2,
        };
        let far = lies(a).cmp(&lies(b));
        far.then(a.at.1.total_cmp(&b.at.1))
    });
    for part in parts {
        let middle = (wide as f32 / 2.0, high as f32 / 2.0);
        let foot = if part.above || sprite.cells != (1, 1) {
            middle.1
        } else {
            high as f32 * GROUND
        };
        let from = (middle.0 - part.at.0, foot + part.at.1);
        let mut canvas = if part.plain {
            Canvas::exact(side)
        } else {
            Canvas::new(side, 1)
        };
        let mut shadow = Canvas::exact(side);
        for coat in &part.coats {
            let paint = coat.paint(ramps)?;
            coat.form.faces(&mut |corners, _| {
                let (placed, light) = part.placed(&corners, from);
                let over = if sprite.wraps { -1..=1 } else { 0..=0 };
                for (across, down) in over.clone().flat_map(|x| over.clone().map(move |y| (x, y))) {
                    let by = ((across * wide) as f32, (down * high) as f32, 0.0);
                    let corners: Vec<Place> = placed.iter().map(|&at| added(at, by)).collect();
                    canvas.lay(&corners, light, paint);
                }
                if !(part.floats || part.plain) {
                    // What lies is low: its shadow is a pixel off.
                    let fallen: Vec<Place> = if part.above {
                        placed.iter().map(|&at| added(at, LOW)).collect()
                    } else {
                        corners.iter().map(|&at| fallen(at, from)).collect()
                    };
                    shadow.lay(&fallen, 1.0, paint);
                }
            });
        }
        let picture = if part.plain {
            canvas.plain()
        } else {
            canvas.painted([INK, 0, 255])
        };
        let shade = shadow.plain();
        for ((own, pixel), dark) in all.iter_mut().zip(&picture.pixels).zip(&shade.pixels) {
            if pixel[3] > 0 {
                *own = (pixel[0], pixel[1], pixel[2]);
            } else if dark[3] > 0 {
                // On what is there, a step down; on nothing, or little, a shadow.
                *own = match *own {
                    (ramp, step, 255) => (ramp, step.saturating_sub(1), 255),
                    _ => (INK, 0, SHADOW),
                };
            }
        }
    }
    let rows = all.chunks(side as usize).take(high as usize);
    Ok(rows
        .flat_map(|row| row[..wide as usize].iter().copied())
        .collect())
}

/// `sprite` as the isometric view has it (D-597): for each of its cells, by rows, a
/// picture `side` pixels a side of what stands or lies there, its place on the ground
/// in the middle and [`foot`] down; its ground, which is `plain`, left out, and no
/// shadows, which the renderer casts.
///
/// # Errors
///
/// A colour the palette has not.
pub fn turned(
    sprite: &Sprite,
    size: u8,
    side: u8,
    ramps: &dyn Fn(&str) -> Option<(u8, u8)>,
) -> Result<Vec<Vec<Step>>, String> {
    let (across, down) = (i32::from(sprite.cells.0), i32::from(sprite.cells.1));
    let none = vec![(0, 0, 0); usize::from(side) * usize::from(side)];
    let mut all = vec![none; (across * down) as usize];
    let mut parts: Vec<(f32, usize, Place, &Part)> = Vec::new();
    for part in sprite.parts.iter().filter(|part| !part.plain) {
        // Which cell it stands in, and where in that.
        let cells = |at: f32, all: i32| at / f32::from(size) + all as f32 / 2.0;
        let (x, y) = (cells(-part.at.0, across), cells(part.at.1, down));
        let (column, row) = (
            (x.floor() as i32).clamp(0, across - 1),
            (y.floor() as i32).clamp(0, down - 1),
        );
        let middle = |cell: i32, all: i32| (cell as f32 + 0.5 - all as f32 / 2.0) * f32::from(size);
        let own = (
            part.at.0 + middle(column, across),
            part.at.1 - middle(row, down),
            part.at.2,
        );
        // One alone is where its own ground is, which was not in the middle.
        let own = if sprite.cells == (1, 1) {
            (0.0, 0.0, part.at.2)
        } else {
            own
        };
        let near = seen((part.at.0, part.at.1, 0.0), ISOMETRIC).1;
        parts.push((near, (row * across + column) as usize, own, part));
    }
    parts.sort_by(|a, b| b.3.above.cmp(&a.3.above).then(a.0.total_cmp(&b.0)));
    let feet = (f32::from(side) / 2.0, f32::from(foot(side)));
    for (_, cell, at, part) in parts {
        let mut canvas = Canvas::new(i32::from(side), 1);
        for coat in &part.coats {
            let paint = coat.paint(ramps)?;
            coat.form.faces(&mut |corners, _| {
                // What lies is in the light it has as it lies.
                let looks = |&(right, ahead, up): &Place| {
                    if part.above {
                        (right, up, -ahead)
                    } else {
                        (right, ahead, up)
                    }
                };
                let light: Vec<Place> = corners.iter().map(looks).collect();
                let light = bright(&light, if part.above { 0 } else { ISOMETRIC });
                let place = |&corner: &Place| {
                    added(seen(added(corner, at), ISOMETRIC), (feet.0, feet.1, 0.0))
                };
                let corners: Vec<Place> = corners.iter().map(place).collect();
                canvas.lay(&corners, light, paint);
            });
        }
        let picture = canvas.painted([INK, 0, 255]);
        let filled = all[cell].iter_mut().zip(&picture.pixels);
        for (own, pixel) in filled.filter(|it| it.1[3] > 0) {
            *own = (pixel[0], pixel[1], pixel[2]);
        }
    }
    Ok(all)
}

/// How far down a picture `side` pixels a side, in the isometric view, what stands
/// in it stands: two thirds.
#[must_use]
pub const fn foot(side: u8) -> u8 {
    side - side / 3
}

/// Where the shadow of a place of a thing that stands at `from` falls.
fn fallen((right, ahead, up): Place, from: (f32, f32)) -> Place {
    let (x, y, near) = seen((right, ahead, 0.0), 0);
    let up = up.clamp(0.0, HIGH);
    (from.0 + x + up * FALLS.0, from.1 + y + up * FALLS.1, near)
}

impl Part {
    /// Where a flat piece of it is in the picture, and how bright it is.
    fn placed(&self, corners: &[Place], from: (f32, f32)) -> (Vec<Place>, f32) {
        // From above it is as what stands is from before, its far side up.
        let turned = |&(right, ahead, up): &Place| {
            if self.above {
                (right, up, -ahead)
            } else {
                (right, ahead, up)
            }
        };
        let corners: Vec<Place> = corners.iter().map(turned).collect();
        let light = bright(&corners, 0);
        let lifted = seen((0.0, 0.0, self.at.2), 0).1;
        let place = |&at: &Place| {
            if self.above {
                return (from.0 - at.0, from.1 - at.2, at.1 + self.at.2);
            }
            let (x, y, near) = seen(at, 0);
            (from.0 + x, from.1 + y + lifted, near)
        };
        (corners.iter().map(place).collect(), light)
    }
}

impl Coat {
    /// Its tones as steps of its ramp.
    fn paint(&self, ramps: &dyn Fn(&str) -> Option<(u8, u8)>) -> Result<Paint, String> {
        let name = self.ramp.trim_end_matches(['-', '+']);
        let turns = self.ramp[name.len()..].chars();
        let by: i32 = turns.map(|turn| if turn == '-' { -1 } else { 1 }).sum();
        let (ramp, last) = match name {
            "ink" => (INK, 0),
            "glint" => (GLINT, 0),
            _ => ramps(name).ok_or_else(|| format!("no ramp {name}"))?,
        };
        let step = |tone: i32| {
            [
                ramp,
                (tone + by).clamp(0, i32::from(last)) as u8,
                self.clear,
            ]
        };
        Ok(Paint {
            tones: [0, 1, 2, 3].map(step),
            line: [ramp, 0, 255],
            shade: self.shade,
            // What is small and plain is seen, were it but a pixel.
            glows: self.shade == Shade::Even,
        })
    }
}

/// Parses the sprites `scripts/art/models.py` has made of the models.
///
/// # Errors
///
/// Where it is not as it should be.
pub fn parse_sheets(text: &str) -> Result<Sheets, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ramps `stone`, of five steps, and `boot`, of three.
    fn ramps(name: &str) -> Option<(u8, u8)> {
        match name {
            "stone" => Some((1, 4)),
            "boot" => Some((2, 2)),
            _ => None,
        }
    }

    fn sprite(text: &str) -> Sprite {
        let all = parse_sheets(&format!("{{\"sheet\": {{\"it\": {text}}}}}")).unwrap();
        all["sheet"]["it"].clone()
    }

    fn picture(text: &str) -> Vec<Step> {
        painted(&sprite(text), 16, &ramps).unwrap()
    }

    /// A box as high as it is wide, before `back`, in `ramp`.
    const BLOCK: &str = r#"coats: [
        (form: Mesh(points: [(-4, 3, 0), (4, 3, 0), (4, 3, 6), (-4, 3, 6)], faces: [[0, 1, 2, 3]]), ramp: "stone"),
        (form: Mesh(points: [(-4, 3, 6), (4, 3, 6), (4, -3, 6), (-4, -3, 6)], faces: [[0, 1, 2, 3]]), ramp: "boot+", shade: Even),
    ]"#;

    #[test]
    fn a_thing_stands_in_its_cell_with_a_line_and_a_shadow() {
        let all = picture(&format!("(parts: [({BLOCK})])"));
        assert_eq!(all.len(), 256);
        let at = |x: usize, y: usize| all[y * 16 + x];
        // Its front, its top, which is no lighter than its ramp goes; the line
        // about it, in its deepest, and ink below.
        assert_eq!(at(8, 12), (1, 2, 255));
        assert_eq!(at(8, 8), (2, 2, 255));
        assert_eq!((at(3, 12), at(8, 15)), ((1, 0, 255), (INK, 0, 255)));
        // Its shadow, to the right.
        assert_eq!(at(13, 14), (INK, 0, SHADOW));
        let hung = picture(&format!("(parts: [(floats: true, {BLOCK})])"));
        assert!(hung.iter().all(|it| it.2 != SHADOW));
        let higher = picture(&format!("(parts: [(at: (0, 0, 4), {BLOCK})])"));
        assert_eq!(higher[4 * 16 + 8], (2, 2, 255));
    }

    #[test]
    fn ground_is_seen_from_above_to_the_pixel_and_goes_round_its_edges() {
        let slab = |more: &str, coat: &str| {
            format!(
                r#"(above: true, plain: true{more}, coats: [(form: Mesh(
                    points: [(-9, 2, 0), (-5, 2, 0), (-5, -2, 0), (-9, -2, 0)], faces: [[0, 1, 2, 3]],
                ), ramp: "stone-"{coat})])"#
            )
        };
        let all = picture(&format!("(wraps: true, parts: [{}])", slab("", "")));
        let on: Vec<usize> = (0..256).filter(|&at| all[at].2 > 0).collect();
        // Four by four: three columns at the one edge, one at the other.
        assert_eq!(on.len(), 16);
        assert_eq!(on[..4], [96, 109, 110, 111]);
        assert!(on.iter().all(|&at| all[at] == (1, 1, 255)));
        let alone = picture(&format!(
            "(parts: [{}])",
            slab("", ", clear: 90, shade: Even")
        ));
        let on: Vec<Step> = alone.into_iter().filter(|it| it.2 > 0).collect();
        assert_eq!(on, [(1, 1, 90); 12]);
    }

    #[test]
    fn the_nearer_stands_before_and_a_shadow_darkens_the_ground() {
        let floor = r#"(above: true, plain: true, coats: [(form: Flat([
            (-16, -16, 0), (16, -16, 0), (16, 16, 0), (-16, 16, 0)]), ramp: "stone", shade: Even)])"#;
        let text = format!("(cells: (2, 1), parts: [(at: (4, 2, 0), {BLOCK}), {floor}])");
        let all = picture(&text);
        assert_eq!(all.len(), 32 * 16);
        assert_eq!(all[0], (1, 2, 255));
        assert!(all.contains(&(2, 2, 255)) && all.contains(&(1, 1, 255)));
        // What lies is on the ground, whichever is told of first, and under the rest.
        let lies = r#"(above: true, at: (12, 4, 0), coats: [(form: Flat([
            (-3, -3, 1), (3, -3, 1), (3, 3, 1), (-3, 3, 1)]), ramp: "boot", shade: Even)]), "#;
        let more = picture(&text.replace("parts: [", &format!("parts: [{lies}")));
        assert_eq!(
            (more[12 * 32 + 4], all[12 * 32 + 4]),
            ((2, 2, 255), (1, 2, 255))
        );
        // A shadow on what is seen through is a shadow.
        let thin = text.replace("shade: Even)])]", "shade: Even, clear: 90)])]");
        assert!(picture(&thin).contains(&(INK, 0, SHADOW)));
    }

    #[test]
    fn in_the_isometric_view_each_cell_has_what_stands_in_it() {
        // D-597: the one in the left cell, the other in the right; and no ground.
        let floor = r#"(above: true, plain: true, coats: [(form: Flat([
            (-16, -8, 0), (16, -8, 0), (16, 8, 0), (-16, 8, 0)]), ramp: "stone")])"#;
        let text = format!(
            "(cells: (2, 1), parts: [{floor}, (at: (8, 0, 0), {BLOCK}), (at: (-8, 2, 0), {BLOCK}), (at: (-9, 0, 0), above: true, {BLOCK})])"
        );
        let all = turned(&sprite(&text), 16, 33, &ramps).unwrap();
        assert_eq!(all.len(), 2);
        let filled = |cell: &[Step]| cell.iter().filter(|it| it.2 > 0).count();
        assert!(filled(&all[0]) > 60 && filled(&all[1]) > filled(&all[0]));
        // Its front is seen from one side, its top from above it: a diamond.
        let at = |x: usize, y: usize| all[0][y * 33 + x];
        assert_eq!(foot(33), 22);
        assert_eq!(at(16, 16), (2, 2, 255));
        assert_eq!(at(14, 21).0, 1);
        assert!(all.iter().flatten().all(|it| it.2 != SHADOW));
        // One alone stands in the middle, wherever it was put.
        let alone = |at: &str| {
            turned(
                &sprite(&format!("(parts: [(at: {at}, {BLOCK})])")),
                16,
                33,
                &ramps,
            )
        };
        assert_eq!(alone("(0, 0, 0)"), alone("(3, 4, 0)"));
        let wrong = sprite(r#"(parts: [(coats: [(form: Flat([]), ramp: "gilt")])])"#);
        assert!(turned(&wrong, 16, 33, &ramps).is_err());
    }

    #[test]
    fn ink_is_ink_and_a_ramp_there_is_none_of_is_said() {
        let coat = |ramp: &str| {
            format!(
                r#"(parts: [(above: true, coats: [(form: Flat([
                    (-4, -4, 0), (4, -4, 0), (4, 4, 0), (-4, 4, 0)]), ramp: "{ramp}")])])"#
            )
        };
        assert_eq!(picture(&coat("ink+"))[8 * 16 + 8], (INK, 0, 255));
        assert_eq!(picture(&coat("glint"))[8 * 16 + 8], (GLINT, 0, 255));
        let wrong = painted(&sprite(&coat("gilt-")), 16, &ramps);
        assert_eq!(wrong.unwrap_err(), "no ramp gilt");
        assert!(parse_sheets("{").is_err());
    }
}

//! Shadows (D-599): what stands throws its own picture over the floor, away from the
//! lights nearest it, or from the sun where it is not dark.

use crate::figure::FEET;
use crate::figure::cells::FIGURE;
use crate::scene::Sprite;
use std::collections::BTreeSet;
use std::rc::Rc;

/// How high the lights are, in tiles; and the shortest and the longest a shadow is, by
/// how high what casts it is.
const LAMP: f32 = 1.7;
const SHORT: f32 = 0.45;
const LONG: f32 = 1.3;
/// How dark a shadow is at a light, and by day; and the way the sun throws one.
const DARK: f32 = 0.7;
const DAY: f32 = 0.42;
const SUN: (f32, f32) = (0.62, -0.3);
/// How many lights throw one.
const LIGHTS: usize = 2;
/// Where in its tile a thing stands, by share of it.
const STANDS: f32 = 0.86;
/// The bytes of a shadow.
pub(crate) const SHADOW: u64 = 24;

/// The lights of what is shown (D-427): the corner of each one's tile, and how many
/// tiles it reaches; and how dark it is without them, none by day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lit {
    /// Each light.
    pub lights: Vec<((f32, f32), u32)>,
    /// How dark it is where none reaches.
    pub dark: Option<u8>,
    /// The tiles no light goes through: rock and walls.
    pub solid: Rc<Solid>,
}

/// Which tiles are solid, as a map of them that is quick to ask, as it is asked some
/// thousands of times a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    from: (i32, i32),
    wide: usize,
    set: Vec<bool>,
}

impl Solid {
    /// The map of `tiles`.
    #[must_use]
    pub fn new(tiles: &BTreeSet<(i32, i32)>) -> Self {
        let of = |with: fn(i32, i32) -> i32| {
            let both = tiles.iter().copied();
            both.reduce(|a, b| (with(a.0, b.0), with(a.1, b.1)))
        };
        let Some((from, to)) = of(i32::min).zip(of(i32::max)) else {
            return Self::default();
        };
        let wide = (to.0 - from.0 + 1) as usize;
        let mut set = vec![false; wide * (to.1 - from.1 + 1) as usize];
        for (x, y) in tiles {
            set[(y - from.1) as usize * wide + (x - from.0) as usize] = true;
        }
        Self { from, wide, set }
    }

    fn has(&self, at: (f32, f32)) -> bool {
        let x = at.0.floor() as i32 - self.from.0;
        let y = at.1.floor() as i32 - self.from.1;
        let within = x >= 0 && y >= 0 && (x as usize) < self.wide;
        within && self.set.get(y as usize * self.wide + x as usize) == Some(&true)
    }
}

impl Lit {
    /// Whether light gets from `from` to `to`, places in tiles, past all that is
    /// solid but for what `to` is at the edge of.
    #[must_use]
    pub fn reaches(&self, from: (f32, f32), to: (f32, f32)) -> bool {
        let (east, south) = (to.0 - from.0, to.1 - from.1);
        let far = east.hypot(south);
        let steps = ((far - EDGE) * 3.0).max(0.0) as u8;
        (1..=steps).all(|step| {
            let share = f32::from(step) / 3.0 / far;
            let at = (from.0 + east * share, from.1 + south * share);
            !self.solid.has(at)
        })
    }
}

/// How near its end light may be within what is solid: at the face of a wall, in tiles.
const EDGE: f32 = 0.4;

/// Where a shadow goes, for each tile what casts it is high, and how dark it is.
type Cast = ((f32, f32), f32);

/// The shadows of one that stands at `at`, of the lights nearest it, or the sun.
fn thrown(at: (f32, f32), lit: &Lit) -> Vec<Cast> {
    if lit.dark.is_none() {
        return vec![(SUN, DAY)];
    }
    let mut near: Vec<Cast> = Vec::new();
    for &((x, y), reach) in &lit.lights {
        let off = (at.0 - x - 0.5, at.1 - y - STANDS);
        let far = off.0.hypot(off.1);
        // None of a light on what has it, nor where it hardly reaches.
        let close = ((far - 0.4) / 0.5).clamp(0.0, 1.0);
        let much = close * (1.0 - far / (reach.max(1) as f32 * 0.9));
        if much > 0.0 && lit.reaches((x + 0.5, y + 0.5), (at.0, at.1 - 0.3)) {
            let long = (far / LAMP).clamp(SHORT, LONG) / far;
            near.push(((off.0 * long, off.1 * long), much));
        }
    }
    near.sort_by(|a, b| b.1.total_cmp(&a.1));
    // Less, the less stronger each is than the next, that throws none: as they change
    // places while it walks, its shadows come and go little by little.
    let next = near.get(LIGHTS).map_or(0.0, |it| it.1);
    near.truncate(LIGHTS);
    near.retain(|it| it.1 > next);
    for it in &mut near {
        let much = it.1.sqrt().min(1.0);
        it.1 = DARK * much * (4.0 * (it.1 - next) / it.1).min(1.0);
    }
    near
}

/// A thing that stands: its tile, how many pixels down in it its foot is, and where
/// that tile is.
pub(crate) type Stood = (u16, u8, (f32, f32));

/// The shadows, as the card takes them, of the creatures among `sprites`, `blend` of
/// the way from the tick before to now, and of the things `tiles`.
pub(crate) fn shadows<'a>(
    sprites: impl Iterator<Item = &'a Sprite>,
    tiles: &[Stood],
    blend: f32,
    lit: &Lit,
) -> Vec<u8> {
    let creatures = sprites.filter(|it| it.tile & FIGURE != 0).map(|sprite| {
        let at = sprite.at(blend);
        let foot = |at: f32, foot: i32| at + foot as f32 / 32.0;
        let tile = u32::from(sprite.tile);
        (tile, (foot(at.0, FEET.0), foot(at.1, FEET.1)))
    });
    let things = tiles.iter().map(|&(tile, foot, (x, y))| {
        let down = f32::from(foot) / 32.0;
        (u32::from(tile) | u32::from(foot) << 16, (x + 0.5, y + down))
    });
    let mut bytes = Vec::new();
    for (tile, at) in creatures.chain(things) {
        for (way, much) in thrown(at, lit) {
            let floats = [at.0, at.1, way.0, way.1, much];
            bytes.extend(floats.iter().flat_map(|it| it.to_le_bytes()));
            bytes.extend(tile.to_le_bytes());
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_is_thrown_away_from_the_nearest_lights_or_the_sun() {
        let at = (5.5, 5.0 + STANDS);
        assert_eq!(thrown(at, &Lit::default()), [(SUN, DAY)]);
        let lit = |lights: &[((f32, f32), u32)]| Lit {
            lights: lights.to_vec(),
            dark: Some(200),
            ..Lit::default()
        };
        // In the dark, and of the light it has itself, none.
        assert_eq!(thrown(at, &lit(&[((5.0, 5.0), 6), ((20.0, 5.0), 6)])), []);
        // Of two, one from each; darker and shorter by the nearer.
        let two = [((3.0, 5.0), 8), ((5.0, 9.0), 8)];
        let cast = thrown(at, &lit(&two));
        assert_eq!(cast.len(), 2);
        assert!(cast[0].0.0 > 0.0 && cast[0].0.1.abs() < 1e-5);
        assert!(cast[1].0.1 < 0.0 && cast[1].0.0.abs() < 1e-5);
        assert!(cast[0].1 > cast[1].1 && cast[0].0.0 < -cast[1].0.1);
        // A third as near as the second takes its place by and by, and not at once.
        let three = [two[0], two[1], ((5.0, 1.0), 8)];
        assert_eq!(thrown(at, &lit(&three)).len(), 1);
        // And none from behind a wall.
        let mut walled = lit(&two);
        walled.solid = Rc::new(Solid::new(&BTreeSet::from([(4, 5), (9, 9)])));
        assert_eq!(thrown(at, &walled).len(), 1);
        assert!(!walled.reaches((3.5, 5.5), (6.0, 5.5)));
        assert!(walled.reaches((3.5, 5.5), (4.2, 5.5)), "its face is lit");
    }

    #[test]
    fn creatures_and_things_that_stand_have_them() {
        let sprite = |tile, x| Sprite {
            tile,
            from: (x, 2.0),
            to: (x + 1.0, 2.0),
            scale: 2.0,
            offset: (0.0, 0.0),
            hop: (0.0, 0.0),
            still: false,
        };
        let sprites = [sprite(FIGURE | 3, 4.0), sprite(7, 9.0)];
        let bytes = shadows(sprites.iter(), &[(5, 28, (1.0, 1.0))], 0.5, &Lit::default());
        assert_eq!(bytes.len() as u64, 2 * SHADOW);
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert!((float(0) - 5.5).abs() < 1e-6);
        assert!((float(24) - 1.5).abs() < 1e-6);
        assert_eq!(bytes[44..48], [5, 0, 28, 0]);
    }
}

//! What a part of the place is for (D-617), written over it on the channel for a
//! moment now and then: a faint tint, and its name as faint in the middle of it, as
//! what the architect means it for, which it may not be yet (D-624).

use crate::broadcast::Eyes;
use crate::card::wide;
use crate::sheet::{column, heat_tiles, word};
use antwika_gui::{CELL, unit};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::say;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How long it takes to come and to go, and how long it is there, in seconds.
const COMES: f32 = 0.6;
const LASTS: f32 = 2.8;
/// How few tiles of a part must be in view for it to be named.
const LEAST: usize = 9;
/// How far from what the ground is named for it reaches, in tiles.
const ROUND: i32 = 2;
/// Till how many others were named it is not again.
const PASSED: usize = 2;
/// How often it looks for one, when one is due, in seconds.
const LOOKS: f32 = 1.0;

/// How far out of the middle of the view a part may be, of all the way to its edge.
const WITHIN: f32 = 0.8;

/// What is over the name of each, and how large it is by that.
fn plan() -> String {
    say("Architect's plan:")
}
const SMALL: f32 = 0.42;
/// The ground on the surface is laid out for nothing (D-623).
pub(crate) const SURFACE: i32 = 0;

type Tiles = BTreeSet<(i32, i32)>;

/// One named now: what it is, where, in what colour.
#[derive(Clone, Debug, PartialEq)]
struct Zone {
    name: String,
    level: i32,
    tiles: Tiles,
    color: [u8; 3],
    age: f32,
}

/// The one there is, if any, those before it, and how long till the next.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hints {
    on: Option<Zone>,
    lately: VecDeque<String>,
    rests: f32,
}

impl Hints {
    /// `passed` seconds on: there is one more if it is time, and the view, of `view`
    /// tiles each way from the middle of `camera`, is `calm`.
    pub(crate) fn step(
        &mut self,
        eyes: &Eyes<'_>,
        passed: f32,
        (camera, level, view): (&Camera, i32, (f32, f32)),
        calm: bool,
    ) {
        self.on.iter_mut().for_each(|zone| {
            // What is not to be there any more goes.
            let out = LASTS - COMES;
            let goes = !calm || zone.level != level;
            zone.age = if goes { zone.age.max(out) } else { zone.age } + passed;
        });
        self.on.take_if(|zone| zone.age >= LASTS);
        self.rests -= passed;
        let named = eyes.deeper().and_then(|deeper| deeper.zones.as_ref());
        let named = named.filter(|_| calm && level != SURFACE);
        let Some(zones) = named.filter(|_| self.on.is_none() && self.rests <= 0.0) else {
            return;
        };
        self.rests = LOOKS;
        let middle = camera.center;
        let seen = |&(x, y): &(i32, i32)| {
            let off = (x as f32 + 0.5 - middle.0, y as f32 + 0.5 - middle.1);
            off.0.abs() <= view.0 * WITHIN
                && off.1.abs() <= view.1 * WITHIN
                && eyes.known((x, y), level)
        };
        let far = view.0.max(view.1).ceil() as i32;
        let around = (middle.0.floor() as i32, middle.1.floor() as i32);
        let solid = eyes.solids(around, far + 1, level);
        let open = |at: &(i32, i32)| seen(at) && !solid.contains(at);
        let mut all = eyes.districted(&zones.areas, level, &open);
        for (component, name) in &zones.round {
            let tiles = eyes.round(component, level, &open);
            all.push((name.clone(), [235, 240, 245], tiles));
        }
        all.retain(|(name, _, tiles)| tiles.len() >= LEAST && !self.lately.contains(name));
        // The least of them first: it is the one not seen otherwise.
        let next = all.into_iter().min_by_key(|(_, _, tiles)| tiles.len());
        let Some((name, color, tiles)) = next else {
            return;
        };
        self.lately.push_back(name.clone());
        let over = self.lately.len().saturating_sub(PASSED);
        self.lately.drain(..over);
        self.rests = zones.apart as f32;
        self.on = Some(Zone {
            name,
            level,
            tiles,
            color,
            age: 0.0,
        });
    }

    /// Draws the one there is, if it is on `level`.
    pub(crate) fn draw(
        &self,
        overlay: &mut Overlay,
        (camera, size, level): (&Camera, (f32, f32), i32),
    ) {
        let Some(zone) = self.on.as_ref().filter(|zone| zone.level == level) else {
            return;
        };
        let share = (zone.age / COMES).min((LASTS - zone.age) / COMES);
        let share = share.clamp(0.0, 1.0);
        let [r, g, b] = zone.color;
        let tint = |alpha: f32| [r, g, b, (alpha * share) as u8];
        let pixel = |x: f32, y: f32| {
            (
                (x - camera.center.0) * camera.zoom + size.0 / 2.0,
                (y - camera.center.1) * camera.zoom + size.1 / 2.0,
            )
        };
        let (side, thin) = (camera.zoom, (camera.zoom / 16.0).max(1.0));
        for &(x, y) in &zone.tiles {
            let at = pixel(x as f32, y as f32);
            overlay.fill(at, (side, side), tint(30.0));
            // A fine line where it ends.
            let edges = [
                ((x - 1, y), (0.0, 0.0), (thin, side)),
                ((x + 1, y), (side - thin, 0.0), (thin, side)),
                ((x, y - 1), (0.0, 0.0), (side, thin)),
                ((x, y + 1), (0.0, side - thin), (side, thin)),
            ];
            for (next, off, wide) in edges {
                if !zone.tiles.contains(&next) {
                    overlay.fill((at.0 + off.0, at.1 + off.1), wide, tint(70.0));
                }
            }
        }
        // Its name, in the middle of it, no wider than it and not too small to read.
        let many = zone.tiles.len().max(1) as f32;
        let sum = zone.tiles.iter().fold((0.0, 0.0), |sum, at| {
            (sum.0 + at.0 as f32 + 0.5, sum.1 + at.1 as f32 + 0.5)
        });
        let middle = pixel(sum.0 / many, sum.1 / many);
        let (least, most) = zone.tiles.iter().fold((i32::MAX, i32::MIN), |ends, at| {
            (ends.0.min(at.0), ends.1.max(at.0))
        });
        let room = (most - least + 1) as f32 * side * 0.9;
        let name = zone.name.to_uppercase();
        let k = unit(size);
        let scale = (room / wide(&name, 1.0)).clamp(1.0 * k, 2.6 * k);
        // In the picture, wherever that has gone since.
        let half = wide(&name, scale) / 2.0 + 6.0 * k;
        let across = middle.0.clamp(half, (size.0 - half).max(half));
        let corner = (
            across - wide(&name, scale) / 2.0,
            middle.1 - CELL.1 * scale / 2.0,
        );
        let shade = (corner.0 + scale * 0.6, corner.1 + scale * 0.6);
        overlay.text(shade, scale, [14, 12, 20, (130.0 * share) as u8], &name);
        let ink = [r, g, b].map(|tone| tone.saturating_add(70));
        let ink = [ink[0], ink[1], ink[2], (200.0 * share) as u8];
        overlay.text(corner, scale, ink, &name);
        let small = (scale * SMALL).max(k * 0.8);
        let over = (
            (across - wide(&plan(), small) / 2.0).clamp(0.0, size.0),
            corner.1 - CELL.1 * small - 2.0 * k,
        );
        let shade = (over.0 + small * 0.6, over.1 + small * 0.6);
        overlay.text(shade, small, [14, 12, 20, (110.0 * share) as u8], &plan());
        overlay.text(over, small, [226, 224, 230, (150.0 * share) as u8], &plan());
    }
}

impl Eyes<'_> {
    /// Each part of `level` laid out for something, as `areas` call them, in the
    /// colour of its map: the tiles of it that are `open`.
    fn districted(
        &self,
        areas: &[String],
        level: i32,
        open: &dyn Fn(&(i32, i32)) -> bool,
    ) -> Vec<(String, [u8; 3], Tiles)> {
        let key = self.deeper().and_then(|deeper| deeper.districts.as_ref());
        let heats = self.inspect.heats.iter();
        let heat = key.and_then(|(key, _)| heats.clone().find(|heat| heat.key == *key));
        let mut by: BTreeMap<i64, Tiles> = BTreeMap::new();
        let tiles = heat.map(|heat| heat_tiles(self.world, self.inspect, heat, level));
        for (at, kind) in tiles.unwrap_or_default() {
            if open(&at) {
                by.entry(kind).or_default().insert(at);
            }
        }
        let named = by.into_iter().filter_map(|(kind, tiles)| {
            let at = usize::try_from(kind - 1).ok()?;
            let (r, g, b) = heat?.kinds.get(at)?.1;
            Some((areas.get(at)?.clone(), [r, g, b], tiles))
        });
        named.collect()
    }

    /// The tiles of `level` that are `open`, near any with `component`.
    fn round(&self, component: &str, level: i32, open: &dyn Fn(&(i32, i32)) -> bool) -> Tiles {
        let place = self.report().map(|report| &report.place);
        let place = place.into_iter().flat_map(|(of, x, y, z)| {
            let id = self.world.component_id(component);
            let set = id.and_then(|id| self.world.set(id));
            let all = column(self.world, of, x).into_iter();
            let all = all.filter(move |it| set.is_some_and(|set| set.contains(it.0)));
            all.filter_map(move |(slot, east)| {
                let get = |field: &str| Some(word(self.world, of, slot, field)?.cast_signed());
                (get(z)? == level).then_some((east.cast_signed(), get(y)?))
            })
        });
        let near = place.flat_map(|(x, y)| {
            let down = y - ROUND..=y + ROUND;
            down.flat_map(move |y| (x - ROUND..=x + ROUND).map(move |x| (x, y)))
        });
        near.filter(|at| open(at)).collect()
    }
}

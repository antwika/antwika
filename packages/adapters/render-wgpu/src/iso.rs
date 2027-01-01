//! The world isometric (D-597): what its tiles are in that view, and the drawing of
//! them: the same layers and sprites as from above, laid on the ground or stood up.

use crate::camera::Camera;
use crate::figure::cells::{FIGURE, corner};
use crate::figure::{FEET, SIDE};
use crate::scene::{Bounds, Sprite};
use crate::tileset::Tileset;
use crate::{Image, Key};
use serde::Deserialize;
use std::collections::BTreeMap;

/// How high a block is, in tiles: as high as the faces of rock are drawn.
const HIGH: f32 = 15.0 / 32.0;
/// A tile's number in the view's own atlas, and no tile.
const OWN: u32 = 0x4000_0000;
const NONE: u32 = u32::MAX;
/// What a quad of the ground is: lying there, the top of a block, or its south or east
/// side.
const LIES: u32 = 0;
const TOP: u32 = 1;
const SOUTH: u32 = 2;
const EAST: u32 = 3;
/// The columns of the view's own atlas.
const COLUMNS: u32 = 64;
/// How high the lights are, in tiles; and the shortest and the longest a shadow is, by
/// how high what casts it is.
const LAMP: f32 = 1.5;
const SHORT: f32 = 0.35;
const LONG: f32 = 1.5;
/// How dark a shadow is at a light, and by day; and the way the sun throws one.
const DARK: f32 = 0.6;
const DAY: f32 = 0.3;
const SUN: (f32, f32) = (0.55, -0.2);
/// The bytes of a tile of the ground, of what stands, and of a shadow.
const TILE: u64 = 16;
const STOOD: u64 = 32;
const SHADOW: u64 = 44;

/// How the tiles of a tileset are in this view, beside it in a file of its own, made
/// by `scripts/isometric.py`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Isometric {
    /// The view's own pictures, relative to this file: tiles of ground first.
    pub image: String,
    /// Each tile that is not flat as its atlas has it, by its index.
    pub tiles: BTreeMap<u16, Solid>,
}

/// What a tile is in this view.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Solid {
    /// What lies on the ground, by its number in the view's own atlas.
    pub flat: Option<u16>,
    /// It is a block, `flat` its top, and this its sides.
    pub face: Option<u16>,
    /// What stands there: where its picture is, how large, and where in it it stands.
    pub stands: Option<(u16, u16, u16, u16, i16, i16)>,
    /// It is a small thing, its own tile's picture stood up.
    pub small: bool,
    /// It is over it all: a bubble, a sign, a face.
    pub over: bool,
    /// It lies as high as the blocks are: fog.
    pub high: bool,
}

/// Parses how the tiles of a tileset are in this view.
///
/// # Errors
///
/// Text that is not that.
pub fn parse_isometric(text: &str) -> Result<Isometric, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

/// The lights of what is shown (D-427): the corner of each one's tile, and how many
/// tiles it reaches; and how dark it is without them, none by day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lit {
    pub lights: Vec<((f32, f32), u32)>,
    pub dark: Option<u8>,
}

/// One that stands: where, how high above that, how large, and its picture: where that
/// is, its size, where in it it stands, and of which atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    at: (f32, f32),
    up: f32,
    scale: f32,
    rect: [u16; 4],
    foot: [i16; 2],
    of: u32,
}

impl Stand {
    fn bytes(&self) -> Vec<u8> {
        let floats = [self.at.0, self.at.1, self.up, self.scale];
        let mut bytes: Vec<u8> = floats.iter().flat_map(|it| it.to_le_bytes()).collect();
        bytes.extend(self.rect.iter().flat_map(|it| it.to_le_bytes()));
        bytes.extend(self.foot.iter().flat_map(|it| it.to_le_bytes()));
        bytes.extend(self.of.to_le_bytes());
        bytes
    }
}

/// Where a shadow goes, for each tile what casts it is high, and how dark it is.
type Cast = ((f32, f32), f32);

/// The shadows of one that stands at `at`, of the two lights nearest it, or the sun.
fn shadows(at: (f32, f32), lit: &Lit) -> Vec<Cast> {
    if lit.dark.is_none() {
        return vec![(SUN, DAY)];
    }
    let mut near: Vec<(f32, (f32, f32), f32)> = Vec::new();
    for &((x, y), reach) in &lit.lights {
        let off = (at.0 - x - 0.5, at.1 - y - 0.5);
        let far = off.0.hypot(off.1);
        let share = far / (reach.max(1) as f32 * 0.8);
        // None of a light on what has it, nor where it hardly reaches.
        if far > 0.45 && share < 1.0 {
            near.push((share, off, far));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cast = |&(share, off, far): &(f32, (f32, f32), f32)| {
        let long = (far / LAMP).clamp(SHORT, LONG) / far;
        ((off.0 * long, off.1 * long), DARK * (1.0 - share))
    };
    near.iter().take(2).map(cast).collect()
}

/// How near a light each corner of the tiles seen is: from which corner, how many
/// across and down, and each.
fn lightness(lit: &Lit, camera: &Camera, screen: (f32, f32)) -> ((i32, i32), (u32, u32), Vec<u8>) {
    let corners = [(0.0, 0.0), (screen.0, 0.0), (0.0, screen.1), screen];
    let seen = corners.map(|pixel| camera.world_at(pixel, screen));
    let of = |all: [f32; 4], with: fn(f32, f32) -> f32| all.into_iter().reduce(with);
    let (xs, ys) = (seen.map(|at| at.0), seen.map(|at| at.1));
    let least = |all| of(all, f32::min).unwrap_or(0.0).floor() as i32 - 1;
    let most = |all| of(all, f32::max).unwrap_or(0.0).ceil() as i32 + 2;
    let (left, top) = (least(xs), least(ys));
    let wide = (most(xs) - left + 1).clamp(1, 1024) as u32;
    let high = (most(ys) - top + 1).clamp(1, 1024) as u32;
    let mut near = vec![0_u8; (wide * high) as usize];
    for &((x, y), reach) in &lit.lights {
        let (x, y, reach) = (x + 0.5, y + 0.5, reach.max(1) as f32);
        let span = |at: f32, from: i32, all: u32| {
            let low = ((at - reach).ceil() as i32 - from).clamp(0, all as i32);
            let end = ((at + reach).floor() as i32 - from + 1).clamp(0, all as i32);
            low as u32..end as u32
        };
        for row in span(y, top, high) {
            for column in span(x, left, wide) {
                let off = (
                    (left + column as i32) as f32 - x,
                    (top + row as i32) as f32 - y,
                );
                let own = (255.0 * (1.0 - off.0.hypot(off.1) / reach).max(0.0)) as u8;
                let at = &mut near[(row * wide + column) as usize];
                *at = own.max(*at);
            }
        }
    }
    ((left, top), (wide, high), near)
}

/// What is drawn in a frame, as bytes for the card, and how many of each.
#[derive(Debug, Default, PartialEq)]
struct Frame {
    stands: Vec<u8>,
    shadows: Vec<u8>,
    /// What is over it all, where the sprites of the other view would be drawn.
    over: Vec<Sprite>,
}

/// The world in this view, without its drawing: how its tiles are, and what of its
/// layers lies and what stands.
#[derive(Debug)]
struct Plan {
    /// What each tile is, by its index, as far as any is not flat.
    solids: Vec<Solid>,
    columns: u32,
    /// Where each tile's picture is in its square: its first and last column and row;
    /// and whether it is all of it, and hides what is under it.
    boxes: Vec<(u8, u8, u8, u8)>,
    hides: Vec<bool>,
    /// What the layers are over, and which of its tiles are all fog.
    bounds: Bounds,
    fogged: Vec<bool>,
    /// The tiles on the ground, as bytes; and, of the layers, what stands on it, and
    /// what is over it, each on its tile.
    ground: Vec<u8>,
    stands: Vec<Stand>,
    over: Vec<Sprite>,
}

impl Plan {
    fn new(set: &Isometric, tileset: &Tileset) -> Self {
        let whole = (0, 0, 31, 31);
        let boxes = tileset.tiles.iter().map(|it| it.bounds.unwrap_or(whole));
        let all = set.tiles.keys().last().map_or(0, |last| last + 1);
        let solid = |tile| set.tiles.get(&tile).cloned().unwrap_or_default();
        Self {
            solids: (0..all).map(solid).collect(),
            columns: tileset.columns.max(1),
            boxes: boxes.collect(),
            hides: tileset.tiles.iter().map(|it| it.color.3 == 255).collect(),
            bounds: Bounds::default(),
            fogged: Vec::new(),
            ground: Vec::new(),
            stands: Vec::new(),
            over: Vec::new(),
        }
    }

    /// The picture of what stands by the tile `tile`, if it does.
    fn stood(&self, tile: u16) -> Option<([u16; 4], [i16; 2], u32)> {
        if tile & FIGURE != 0 {
            let side = SIDE as u16;
            let (x, y) = corner(tile & !FIGURE);
            let foot = [FEET.0 as i16, FEET.1 as i16];
            return Some(([x as u16, y as u16, side, side], foot, 2));
        }
        let solid = self.solids.get(usize::from(tile))?;
        if let Some((x, y, wide, high, over, down)) = solid.stands {
            return Some(([x, y, wide, high], [over, down], 0));
        }
        let (left, top, right, foot) = *self.boxes.get(usize::from(tile))?;
        let at = (
            u32::from(tile) % self.columns,
            u32::from(tile) / self.columns,
        );
        let from = |cell: u32, off: u8| (cell * 32 + u32::from(off)) as u16;
        let size = |from: u8, to: u8| u16::from(to - from) + 1;
        let (wide, high) = (size(left, right), size(top, foot));
        let rect = [from(at.0, left), from(at.1, top), wide, high];
        // Its foot a little before the middle of its tile.
        let stands = [16 - i16::from(left), high as i16 - 4];
        solid.small.then_some((rect, stands, 1))
    }

    /// Takes the layers of keys `layers`, bottom first, over `bounds`.
    fn lay(&mut self, bounds: Bounds, layers: &[Vec<Key>]) {
        let wide = bounds.width.max(1) as usize;
        let none = Solid::default();
        (self.ground, self.stands, self.over) = Default::default();
        let of = |key: &Key| {
            let tile = crate::index(*key);
            (tile != 0 && key[3] & crate::flags::EMPTY == 0).then_some(tile)
        };
        // The topmost layer of each tile that hides the ground under it, and, if it is
        // fog, what stands there too.
        let all = layers.iter().map(Vec::len).max().unwrap_or(0);
        let mut floor = vec![0; all];
        self.bounds = bounds;
        self.fogged = vec![false; all];
        for (layer, keys) in layers.iter().enumerate() {
            for (nth, tile) in keys.iter().map(of).enumerate() {
                let tile = tile.map_or(0, usize::from);
                let solid = self.solids.get(tile).unwrap_or(&none);
                let lies = solid.stands.is_none() && !solid.small && !solid.over;
                if lies && tile != 0 && self.hides.get(tile).is_some_and(|hides| *hides) {
                    floor[nth] = layer;
                    self.fogged[nth] |= solid.high;
                }
            }
        }
        let each = layers.iter().enumerate();
        let each = each.flat_map(|(layer, keys)| {
            let keys = keys.iter().enumerate();
            keys.map(move |(nth, key)| (layer, nth, key))
        });
        let (mut first, mut last) = (Vec::new(), Vec::new());
        for (layer, nth, key) in each {
            let under = layer < floor[nth];
            let Some(tile) = of(key).filter(|_| !(under && self.fogged[nth])) else {
                continue;
            };
            let at = (
                bounds.x as f32 + (nth % wide) as f32,
                bounds.y as f32 + (nth / wide) as f32,
            );
            let solid = self.solids.get(usize::from(tile)).unwrap_or(&none);
            if solid.over {
                self.over.push(still(tile, at));
                continue;
            }
            let stood = self.stood(tile);
            let flat = match solid.flat {
                Some(flat) => OWN | u32::from(flat),
                None if stood.is_none() => u32::from(tile),
                None => NONE,
            };
            if flat != NONE && !under {
                let raised = solid.face.is_some() || solid.high;
                // What is raised and seen through nowhere first: no more is drawn of
                // what it hides.
                let whole = solid.face.is_some() || self.fogged[nth];
                let order = match (raised, whole) {
                    (true, true) => &mut first,
                    (false, _) => &mut self.ground,
                    (true, false) => &mut last,
                };
                let mut lay = |tile: u32, side: u32| {
                    order.extend(at.0.to_le_bytes());
                    order.extend(at.1.to_le_bytes());
                    order.extend(tile.to_le_bytes());
                    order.extend(side.to_le_bytes());
                };
                lay(flat, if raised { TOP } else { LIES });
                // Fog lies on the ground too where that is seen past its edge.
                let past = [(nth % wide + 1 < wide, 1), (true, wide)];
                let past = past.into_iter().filter(|it| it.0);
                let mut past = past.filter_map(|it| self.fogged.get(nth + it.1));
                if self.fogged[nth] && past.any(|fogged| !fogged) {
                    lay(flat, LIES);
                }
                solid.face.into_iter().for_each(|face| {
                    lay(OWN | u32::from(face), SOUTH);
                    lay(OWN | u32::from(face), EAST);
                });
            }
            self.stands.extend(stood.map(|(rect, foot, of)| Stand {
                at: (at.0 + 0.5, at.1 + 0.5),
                up: 0.0,
                scale: 1.0,
                rect,
                foot,
                of,
            }));
        }
        first.append(&mut self.ground);
        first.append(&mut last);
        self.ground = first;
    }

    /// Whether the place `at` is all fog.
    fn hidden(&self, at: (f32, f32)) -> bool {
        let (x, y) = (
            at.0.floor() as i32 - self.bounds.x,
            at.1.floor() as i32 - self.bounds.y,
        );
        let wide = self.bounds.width as i32;
        let nth = (0..wide)
            .contains(&x)
            .then(|| usize::try_from(y * wide + x));
        let fogged = nth.and_then(|nth| self.fogged.get(nth.ok()?));
        fogged.is_some_and(|fogged| *fogged)
    }

    /// What of `sprites`, `blend` of the way from the tick before to now, stands, with
    /// what of the layers does, and its shadows; and what is over it all, as `camera`
    /// sees it.
    fn frame(&self, sprites: &[Vec<Sprite>], blend: f32, lit: &Lit, camera: &Camera) -> Frame {
        let mut stands = self.stands.clone();
        let mut over = self.over.clone();
        for sprite in sprites.iter().flatten() {
            let (x, y) = sprite.at(blend);
            // Where what it is drawn for stands, and how far over that it is.
            let base = (x - sprite.offset.0 + 0.5, y - sprite.offset.1 + 0.5);
            let bob = sprite.bob(blend);
            if self.hidden(base) {
                continue;
            }
            match self.stood(sprite.tile) {
                Some((rect, foot, of)) => stands.push(Stand {
                    at: base,
                    up: if of == 2 { bob } else { bob - sprite.offset.1 },
                    scale: if of == 2 { 1.0 } else { sprite.scale },
                    rect,
                    foot,
                    of,
                }),
                None => over.push(*sprite),
            }
        }
        // The farther first: of two as high on a line of sight, the nearer is seen.
        stands.sort_by(|a, b| (a.at.0 + a.at.1).total_cmp(&(b.at.0 + b.at.1)));
        let mut frame = Frame::default();
        for stand in &stands {
            let bytes = stand.bytes();
            for ((east, south), much) in shadows(stand.at, lit) {
                frame.shadows.extend(&bytes);
                let cast = [east, south, much];
                frame
                    .shadows
                    .extend(cast.iter().flat_map(|it| it.to_le_bytes()));
            }
            frame.stands.extend(bytes);
        }
        // Where the other view, of the same middle, would have each.
        for sprite in over {
            let (x, y) = sprite.at(blend);
            let base = (x - sprite.offset.0 + 0.5, y - sprite.offset.1 + 0.5);
            let (x, y) = camera.pixel(base, 0.0, (0.0, 0.0));
            let at = (
                camera.center.0 + x / camera.zoom + sprite.offset.0 - 0.5,
                camera.center.1 + y / camera.zoom + sprite.offset.1 - 0.5 - sprite.bob(blend),
            );
            frame.over.push(Sprite {
                scale: sprite.scale,
                ..still(sprite.tile, at)
            });
        }
        frame
    }
}

/// The tile `tile` at `at`, staying there.
fn still(tile: u16, at: (f32, f32)) -> Sprite {
    Sprite {
        tile,
        from: at,
        to: at,
        scale: 1.0,
        offset: (0.0, 0.0),
        hop: (0.0, 0.0),
    }
}

/// A buffer of things to draw, grown as needed, and how many there are.
#[derive(Debug, Default)]
struct Many {
    buffer: Option<wgpu::Buffer>,
    count: u32,
}

impl Many {
    /// Takes `bytes`, `each` bytes of them a thing.
    fn take(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8], each: u64) {
        let size = bytes.len() as u64;
        self.count = (size / each) as u32;
        if self.buffer.as_ref().is_none_or(|had| had.size() < size) {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("isometric"),
                size: size.next_power_of_two().max(each),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.buffer.as_ref().expect("made above");
        queue.write_buffer(buffer, 0, bytes);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if let Some(buffer) = self.buffer.as_ref().filter(|_| self.count > 0) {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.count);
        }
    }
}

/// What a frame is drawn on beside the screen: how high each pixel is, as a picture and
/// as the depth, and the lights.
#[derive(Debug)]
struct Aside {
    size: (u32, u32),
    grid: (u32, u32),
    high: wgpu::TextureView,
    depth: wgpu::TextureView,
    lights: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// The drawing of it.
#[derive(Debug)]
pub(crate) struct Iso {
    plan: Plan,
    pub(crate) lit: Lit,
    /// Whether the world is seen so: else its layers are not looked at.
    pub(crate) on: bool,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    beside: wgpu::BindGroupLayout,
    ground: wgpu::RenderPipeline,
    stand: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    night: wgpu::RenderPipeline,
    tiles: Many,
    stands: Many,
    shadows: Many,
    aside: Option<Aside>,
}

fn image(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const HEIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Iso {
    /// For a tileset and how its tiles are, drawing to `format`, over the tileset's
    /// atlas, the view's own and the pictures of creatures.
    pub(crate) fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        format: wgpu::TextureFormat,
        tileset: &Tileset,
        (set, own): (&Isometric, &Image),
        (atlas, figures): (&wgpu::TextureView, &wgpu::TextureView),
    ) -> Self {
        let own = crate::renderer::texture(device, queue, own, wgpu::TextureFormat::Rgba8UnormSrgb);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("isometric"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                image(1),
                image(2),
                image(3),
            ],
        });
        let beside = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("how high"),
            entries: &[image(0), image(1)],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("isometric view"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let views = [atlas, &own, figures];
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }];
        entries.extend(
            (1_u32..)
                .zip(views)
                .map(|(binding, view)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                }),
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("isometric"),
            layout: &layout,
            entries: &entries,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("isometric"),
            source: wgpu::ShaderSource::Wgsl(include_str!("iso.wgsl").into()),
        });
        let pipelines = Pipelines {
            device,
            shader: &shader,
            format,
            layouts: [&layout, &beside],
        };
        let tile = wgpu::vertex_attr_array![0 => Float32x2, 1 => Uint32x2];
        let stood = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Uint16x4, 3 => Sint16x2, 4 => Uint32
        ];
        let cast = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Uint16x4, 3 => Sint16x2, 4 => Uint32,
            5 => Float32x2, 6 => Float32
        ];
        Self {
            plan: Plan::new(set, tileset),
            lit: Lit::default(),
            on: false,
            ground: pipelines.made("ground", Some((TILE, &tile)), Does::Shows),
            stand: pipelines.made("stand", Some((STOOD, &stood)), Does::Shows),
            shadow: pipelines.made("shadow", Some((SHADOW, &cast)), Does::Shades),
            night: pipelines.made("dark", None, Does::Darkens),
            uniform,
            group,
            beside,
            tiles: Many::default(),
            stands: Many::default(),
            shadows: Many::default(),
            aside: None,
        }
    }

    /// Takes the layers of keys `layers` over `bounds`.
    pub(crate) fn lay(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        bounds: Bounds,
        layers: &[Vec<Key>],
    ) {
        if self.on {
            self.plan.lay(bounds, layers);
            self.tiles.take(device, queue, &self.plan.ground, TILE);
        }
    }

    /// Makes ready to draw `sprites` with the layers it has, and tells what is over it
    /// all, where the other view's sprites are to be drawn for it.
    pub(crate) fn ready(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        camera: &Camera,
        screen: (u32, u32),
        (sprites, blend): (&[Vec<Sprite>], f32),
    ) -> Vec<Sprite> {
        let frame = self.plan.frame(sprites, blend, &self.lit, camera);
        self.stands.take(device, queue, &frame.stands, STOOD);
        self.shadows.take(device, queue, &frame.shadows, SHADOW);
        let size = (screen.0 as f32, screen.1 as f32);
        let (from, grid, near) = lightness(&self.lit, camera, size);
        let had = self.aside.take();
        let had = had.filter(|had| had.size == screen && had.grid == grid);
        let aside = had.unwrap_or_else(|| self.aside(device, screen, grid));
        queue.write_texture(
            aside.lights.as_image_copy(),
            &near,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(grid.0),
                rows_per_image: None,
            },
            aside.lights.size(),
        );
        self.aside = Some(aside);
        let view = [
            size.0,
            size.1,
            camera.center.0,
            camera.center.1,
            camera.zoom,
            self.plan.columns as f32,
            COLUMNS as f32,
            HIGH,
            from.0 as f32,
            from.1 as f32,
            grid.0 as f32,
            grid.1 as f32,
            f32::from(self.lit.dark.unwrap_or(0)) / 255.0,
            0.0,
            0.0,
            0.0,
        ];
        let view: Vec<u8> = view.iter().flat_map(|it| it.to_le_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &view);
        frame.over
    }

    fn aside(&self, device: &wgpu::Device, size: (u32, u32), grid: (u32, u32)) -> Aside {
        let texture = |size: (u32, u32), format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("how high"),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let seen =
            |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor::default());
        let high = seen(&texture(size, HEIGHT, drawn | read));
        let depth = seen(&texture(size, DEPTH, drawn));
        let sent = read | wgpu::TextureUsages::COPY_DST;
        let lights = texture(grid, wgpu::TextureFormat::R8Unorm, sent);
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("how high"),
            layout: &self.beside,
            entries: &[entry(0, &high), entry(1, &seen(&lights))],
        });
        Aside {
            size,
            grid,
            high,
            depth,
            lights,
            group,
        }
    }

    /// Draws the ground on `target`, over `background`; and, if nothing is to be
    /// drawn between, all that stands on it.
    pub(crate) fn ground(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        background: wgpu::Color,
        whole: bool,
    ) {
        let clear = Some((background, wgpu::Color::BLACK));
        let mut pass = self.pass(encoder, target, clear);
        self.tiles.draw(&mut pass, &self.ground);
        whole.then(|| self.standing(&mut pass));
    }

    fn standing(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.shadows.draw(pass, &self.shadow);
        self.stands.draw(pass, &self.stand);
    }

    /// Draws what stands on the ground, its shadows under it.
    pub(crate) fn stands(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = self.pass(encoder, target, None);
        self.standing(&mut pass);
    }

    /// Draws the dark over it all.
    pub(crate) fn dark(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let aside = self.aside.as_ref().filter(|_| self.lit.dark.is_some());
        let Some(aside) = aside else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("dark"),
            color_attachments: &[Some(onto(target, None))],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.night);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, &aside.group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// A pass on `target` and on how high it is, both cleared if told to what.
    fn pass<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clear: Option<(wgpu::Color, wgpu::Color)>,
    ) -> wgpu::RenderPass<'a> {
        let aside = self.aside.as_ref().expect("made ready");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("isometric"),
            color_attachments: &[
                Some(onto(target, clear.map(|clear| clear.0))),
                Some(onto(&aside.high, clear.map(|clear| clear.1))),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &aside.depth,
                depth_ops: Some(wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, |_| wgpu::LoadOp::Clear(0.0)),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass
    }
}

fn onto(
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
            store: wgpu::StoreOp::Store,
        },
    }
}

/// What a pipeline does to what is there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    /// Is seen, if it is the nearest, and tells how high it is.
    Shows,
    /// Shades the ground alone.
    Shades,
    /// Darkens it all.
    Darkens,
}

/// What all pipelines of the view are made with.
struct Pipelines<'a> {
    device: &'a wgpu::Device,
    shader: &'a wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    layouts: [&'a wgpu::BindGroupLayout; 2],
}

impl Pipelines<'_> {
    /// The pipeline of the shader's `{name}_vertex` and `{name}_fragment`.
    fn made(
        &self,
        name: &str,
        instances: Option<(u64, &[wgpu::VertexAttribute])>,
        does: Does,
    ) -> wgpu::RenderPipeline {
        let all = [Some(self.layouts[0]), Some(self.layouts[1])];
        let used = if does == Does::Darkens { 2 } else { 1 };
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &all[..used],
                immediate_size: 0,
            });
        let to = |format| {
            Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })
        };
        // Alike, as WebGL has all that is drawn to at once.
        let targets = [to(self.format), to(HEIGHT)];
        let buffers = instances.map(|(stride, attributes)| wgpu::VertexBufferLayout {
            array_stride: stride,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes,
        });
        let buffers = [buffers];
        let count = if does == Does::Darkens { 0 } else { 1 };
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: self.shader,
                    entry_point: Some(&format!("{name}_vertex")),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &buffers[..count],
                },
                fragment: Some(wgpu::FragmentState {
                    module: self.shader,
                    entry_point: Some(&format!("{name}_fragment")),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &targets[..1 + count],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: if count == 0 {
                        wgpu::PrimitiveTopology::TriangleList
                    } else {
                        wgpu::PrimitiveTopology::TriangleStrip
                    },
                    ..wgpu::PrimitiveState::default()
                },
                // The nearest has the greatest depth; of two as near, the later is seen.
                depth_stencil: (count > 0).then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(does == Does::Shows),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tileset::parse_tileset;
    use crate::{flags, key};

    const SET: &str = r#"(image: "own.png", tiles: {
        2: (flat: Some(5), face: Some(6)),
        3: (stands: Some((64, 32, 20, 30, 9, 27)), flat: Some(7)),
        4: (small: true),
        5: (over: true),
        6: (high: true),
    })"#;

    fn plan() -> Plan {
        let tile =
            |name: &str, more: &str| format!("(name: \"{name}\", color: (0, 0, 0, 0){more}),");
        let all = ["none", "flat", "block", "stands"].map(|name| tile(name, ""));
        let small = tile("small", ", bounds: Some((8, 10, 23, 25))");
        let rest = ["over", "fog"].map(|name| tile(name, ""));
        let text = format!(
            "(tile_size: 32, columns: 4, image: \"\", tiles: [{}{small}{}])",
            all.concat(),
            rest.concat(),
        );
        let tileset = parse_tileset(&text).unwrap();
        Plan::new(&parse_isometric(SET).unwrap(), &tileset)
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        let words = bytes.as_chunks::<4>().0.iter();
        words.map(|word| f32::from_le_bytes(*word)).collect()
    }

    const CAMERA: Camera = Camera {
        center: (2.0, 2.0),
        zoom: 32.0,
        turned: true,
    };

    #[test]
    fn a_tile_lies_or_is_a_block_or_stands_or_is_over_it_all() {
        assert!(parse_isometric("(").is_err());
        let mut plan = plan();
        let bounds = Bounds {
            x: 10,
            y: 20,
            width: 4,
            height: 2,
        };
        let mut gone = key(1);
        gone[3] = flags::EMPTY;
        let layers = [
            [1, 2, 3, 4, 5, 6, 0]
                .map(key)
                .into_iter()
                .chain([gone])
                .collect(),
            vec![key(1); 1],
        ];
        plan.lay(bounds, &layers);
        let words: Vec<[u32; 4]> = plan
            .ground
            .as_chunks::<16>()
            .0
            .iter()
            .map(|tile| {
                let words = tile.as_chunks::<4>().0;
                std::array::from_fn(|at| u32::from_le_bytes(words[at]))
            })
            .collect();
        // Its picture, and what it is: a block has a top and two sides, and is first;
        // what is seen through, and as high, is last.
        let told: Vec<[u32; 2]> = words.iter().map(|it| [it[2], it[3]]).collect();
        let own = |tile: u32| OWN | tile;
        assert_eq!(
            told,
            [
                [own(5), TOP],
                [own(6), SOUTH],
                [own(6), EAST],
                [1, LIES],
                [own(7), LIES],
                [1, LIES],
                [6, TOP]
            ]
        );
        assert_eq!(
            (words[6][0], words[6][1]),
            (11.0_f32.to_bits(), 21.0_f32.to_bits())
        );
        // What stands has a picture of its own, or its tile's, as much of it as is
        // filled; each in the middle of its tile.
        assert_eq!(plan.stands.len(), 2);
        assert_eq!(plan.stands[0].at, (12.5, 20.5));
        assert_eq!(
            (plan.stands[0].rect, plan.stands[0].of),
            ([64, 32, 20, 30], 0)
        );
        let small = plan.stands[1];
        assert_eq!(
            (small.rect, small.foot, small.of),
            ([8, 42, 16, 16], [8, 12], 1)
        );
        assert_eq!(plan.over.len(), 1);
        // Ground hides that under it, but not what stands there; fog hides all, and
        // whoever walks there.
        let whole = |tile: u16| {
            let mut plan = self::plan();
            plan.hides[usize::from(tile)] = true;
            plan.lay(bounds, &[vec![key(1)], vec![key(4)], vec![key(tile)]]);
            let walker = vec![vec![still(4, (10.0, 20.0)), still(4, (11.0, 20.0))]];
            let frame = plan.frame(&walker, 1.0, &Lit::default(), &CAMERA);
            let stands = frame.stands.len() as u64 / STOOD;
            (plan.ground.len() as u64 / TILE, plan.stands.len(), stands)
        };
        let all = [whole(1), whole(6), whole(2), whole(4)];
        assert_eq!(all, [(1, 1, 3), (1, 0, 1), (3, 1, 3), (1, 2, 4)]);
        // At its near edges fog lies on the ground as well.
        plan.hides[6] = true;
        let row = Bounds {
            width: 3,
            height: 1,
            ..bounds
        };
        plan.lay(row, &[vec![key(1); 3], [6, 6, 0].map(key).to_vec()]);
        assert_eq!(plan.ground.len() as u64 / TILE, 4);
        // Laid anew, there is nothing left of before.
        plan.lay(bounds, &[]);
        assert!(plan.ground.is_empty() && plan.stands.is_empty() && plan.over.is_empty());
    }

    #[test]
    fn what_moves_stands_where_it_is_and_a_bubble_is_over_its_speaker() {
        let plan = plan();
        let sprite = |tile, at, offset| Sprite {
            offset,
            ..still(tile, at)
        };
        // A creature, a tool held over it, and what it says, all for one at (4, 2).
        let sprites = vec![vec![
            sprite(FIGURE | 1, (3.5, 1.5), (-0.5, -0.5)),
            sprite(4, (4.0, 1.5), (0.0, -0.5)),
            sprite(5, (4.0, 1.0), (0.0, -1.0)),
            sprite(3, (0.0, 0.0), (0.0, 0.0)),
        ]];
        let frame = plan.frame(&sprites, 1.0, &Lit::default(), &CAMERA);
        let stands: Vec<Vec<f32>> = frame
            .stands
            .as_chunks::<32>()
            .0
            .iter()
            .map(|it| floats(&it[..16]))
            .collect();
        // The farthest first; the tool as high as it is held.
        assert_eq!(stands[0], [0.5, 0.5, 0.0, 1.0]);
        assert_eq!(stands[1..], [[4.5, 2.5, 0.0, 1.0], [4.5, 2.5, 0.5, 1.0]]);
        // By day each has one shadow, the sun's.
        assert_eq!(frame.shadows.len() as u64, 3 * SHADOW);
        assert_eq!(floats(&frame.shadows[32..44]), [SUN.0, SUN.1, DAY]);
        // The other view has a tile up where this has it over the speaker.
        let over = frame.over[0];
        let at = CAMERA.pixel((4.5, 2.5), 0.0, (0.0, 0.0));
        let drawn = (
            (over.to.0 - 2.0 + 0.5) * 32.0,
            (over.to.1 - 2.0 + 0.5) * 32.0,
        );
        assert!((drawn.0 - at.0).abs() < 0.01 && (drawn.1 - at.1 + 32.0).abs() < 0.01);
    }

    #[test]
    fn a_shadow_is_thrown_away_from_the_nearest_lights() {
        let lit = |lights: &[((f32, f32), u32)]| Lit {
            lights: lights.to_vec(),
            dark: Some(200),
        };
        // None without a light, nor of one it holds, nor of one too far off.
        for none in [&[][..], &[((3.0, 3.0), 6)], &[((20.0, 3.0), 6)]] {
            assert_eq!(shadows((3.5, 3.5), &lit(none)), []);
        }
        let all = [((1.0, 3.0), 6), ((3.0, 6.0), 6), ((3.0, 0.5), 6)];
        let thrown = shadows((3.5, 3.5), &lit(&all));
        assert_eq!(thrown.len(), 2);
        // The nearest's first and the darkest, to the east of it; the next's south.
        let ((east, south), much) = thrown[0];
        assert!(east > 1.0 && south == 0.0 && much > thrown[1].1);
        assert!(thrown[1].0.1 > 1.0 && thrown[1].0.0 == 0.0);
    }

    #[test]
    fn the_corners_seen_are_told_how_near_a_light_they_are() {
        let lit = Lit {
            lights: vec![((1.5, 1.5), 3), ((-50.0, 1.0), 2)],
            dark: Some(200),
        };
        let ((left, top), (wide, high), near) = lightness(&lit, &CAMERA, (64.0, 64.0));
        assert!(left < 0 && top < 0 && wide == high);
        let at = |x: i32, y: i32| near[((y - top) as u32 * wide + (x - left) as u32) as usize];
        assert_eq!(at(2, 2), 255);
        assert!(at(3, 2) < 255 && at(3, 2) > at(4, 2) && at(4, 2) > 0);
        assert_eq!((at(-1, 2), at(left + wide as i32 - 1, 2)), (0, 0));
    }
}

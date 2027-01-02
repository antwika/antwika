//! The wgpu side: atlas, average colors, key textures, sprites and the
//! pass.

use crate::Key;
use crate::camera::Camera;
use crate::figure::SIDE;
use crate::figure::cells::{ACROSS, DOWN, corner};
use crate::font::Font;
use crate::mips::{Chunk, Level, chain, chunks, cut};
use crate::overlay::Overlay;
use crate::scene::{Bounds, Sprite};
use crate::shadow::{Lit, SHADOW, Stood};
use crate::tileset::{TileInfo, Tileset};

/// The largest chunk side, in tiles. WebGL2 guarantees 2048 texels.
const CHUNK: u32 = 2048;
/// A layer with at most one tile in this many is drawn a tile at a time
/// (D-478).
const SPARSE: usize = 4;
/// The zoom, in pixels a tile, below which a layer is drawn by its mips
/// (D-21), as the shader does.
const NEAR: f32 = 2.0;
/// Bytes a sprite instance: its corner, two floats, and its tile.
const INSTANCE: u64 = 16;
/// The least pixels a tile is at which what stands throws a shadow.
const SHADED: f32 = 12.0;

/// An RGBA8 image, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Four bytes a pixel.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Decodes an 8-bit RGBA PNG.
    ///
    /// # Errors
    ///
    /// Bytes that are not an 8-bit RGBA PNG.
    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let mut rgba = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut rgba)
            .map_err(|error| error.to_string())?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err("not an 8-bit RGBA image".into());
        }
        rgba.truncate(info.buffer_size());
        Ok(Self {
            width: info.width,
            height: info.height,
            rgba,
        })
    }

    /// The color of one pixel.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = usize::try_from((y * self.width + x) * 4).unwrap_or(usize::MAX);
        self.rgba
            .get(i..i + 4)
            .map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
    }
}

struct GpuChunk {
    chunk: Chunk,
    texture: wgpu::Texture,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    levels: u32,
    /// The mip chain as uploaded, to update texel by texel.
    chain: Vec<Level>,
}

/// The texels of a level that changed: from `min` to `max`, inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    min: (u32, u32),
    max: (u32, u32),
}

impl Rect {
    fn of(at: (u32, u32)) -> Self {
        Self { min: at, max: at }
    }

    fn grow(self, at: (u32, u32)) -> Self {
        Self {
            min: (self.min.0.min(at.0), self.min.1.min(at.1)),
            max: (self.max.0.max(at.0), self.max.1.max(at.1)),
        }
    }
}

fn write_level(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    mip_level: u32,
    level: &Level,
    rect: Rect,
) {
    let (width, height) = (rect.max.0 - rect.min.0 + 1, rect.max.1 - rect.min.1 + 1);
    let mut bytes = Vec::with_capacity(usize::try_from(width * height * 4).unwrap_or(0));
    for y in rect.min.1..=rect.max.1 {
        let start = usize::try_from(y * level.width + rect.min.0).unwrap_or(0);
        let end = start + usize::try_from(width).unwrap_or(0);
        bytes.extend(level.keys[start..end].iter().flatten());
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d {
                x: rect.min.0,
                y: rect.min.1,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// Updates one layer's chunks where `changed` tiles of `keys` changed.
fn update_plane(
    queue: &wgpu::Queue,
    width: u32,
    plane: &mut [GpuChunk],
    keys: &[Key],
    changed: &[usize],
) {
    let across = width.div_ceil(CHUNK);
    let mut dirty: Vec<Vec<(u32, u32)>> = vec![Vec::new(); plane.len()];
    for &tile in changed {
        let tile = u32::try_from(tile).unwrap_or(u32::MAX);
        let (x, y) = (tile % width, tile / width);
        let chunk = usize::try_from((y / CHUNK) * across + x / CHUNK).unwrap_or(usize::MAX);
        if let Some(cells) = dirty.get_mut(chunk) {
            cells.push((x % CHUNK, y % CHUNK));
        }
    }
    for (gpu, mut cells) in plane
        .iter_mut()
        .zip(dirty)
        .filter(|(_, cells)| !cells.is_empty())
    {
        let chunk = gpu.chunk;
        let mut rect: Option<Rect> = None;
        for &(x, y) in &cells {
            let source = usize::try_from((chunk.y + y) * width + chunk.x + x).unwrap_or(usize::MAX);
            let target = usize::try_from(y * chunk.width + x).unwrap_or(usize::MAX);
            gpu.chain[0].keys[target] = keys[source];
            rect = Some(rect.map_or(Rect::of((x, y)), |rect| rect.grow((x, y))));
        }
        let mut rects = vec![rect];
        for level in 1..gpu.chain.len() {
            let size = (gpu.chain[level].width, gpu.chain[level].height);
            let mut parents: Vec<(u32, u32)> = cells
                .iter()
                .map(|&(x, y)| ((x / 2).min(size.0 - 1), (y / 2).min(size.1 - 1)))
                .collect();
            parents.sort_unstable();
            parents.dedup();
            let mut rect: Option<Rect> = None;
            parents.retain(|&at| {
                let key = crate::mips::texel(&gpu.chain[level - 1], at, size);
                let i = usize::try_from(at.1 * size.0 + at.0).unwrap_or(usize::MAX);
                let changed = gpu.chain[level].keys[i] != key;
                gpu.chain[level].keys[i] = key;
                if changed {
                    rect = Some(rect.map_or(Rect::of(at), |rect| rect.grow(at)));
                }
                changed
            });
            rects.push(rect);
            cells = parents;
        }
        for (mip_level, (level, rect)) in (0u32..).zip(gpu.chain.iter().zip(rects)) {
            if let Some(rect) = rect {
                write_level(queue, &gpu.texture, mip_level, level, rect);
            }
        }
    }
}

/// The tiles of a layer of `keys` over `bounds`, each a sprite standing on
/// its tile, if they are few (D-478): none at all of an empty layer. None
/// if the layer is to be drawn whole, its tiles many, or turned by flags,
/// which sprites are not.
fn loose(bounds: Bounds, keys: &[Key]) -> Option<Vec<Sprite>> {
    let nothing = |key: &Key| crate::index(*key) == 0 || key[3] & crate::flags::EMPTY != 0;
    let tiles = keys.iter().filter(|key| !nothing(key)).count();
    let turned = keys.iter().any(|key| !nothing(key) && key[3] != 0);
    if turned || tiles * SPARSE > keys.len() {
        return None;
    }
    let width = usize::try_from(bounds.width.max(1)).unwrap_or(1);
    let sprite = |(at, key): (usize, &Key)| {
        let place = (
            bounds.x as f32 + (at % width) as f32,
            bounds.y as f32 + (at / width) as f32,
        );
        Sprite {
            tile: crate::index(*key),
            from: place,
            to: place,
            scale: 1.0,
            offset: (0.0, 0.0),
            hop: (0.0, 0.0),
            still: false,
        }
    };
    let found = keys.iter().enumerate().filter(|(_, key)| !nothing(key));
    Some(found.map(sprite).collect())
}

/// Which cells of the `atlas`, of `size` pixels a side, hide all that is under them: no
/// pixel of them is seen through.
fn solid(tileset: &Tileset, atlas: &Image) -> Vec<bool> {
    let (size, columns) = (tileset.tile_size, tileset.columns.max(1));
    let cells = u32::try_from(tileset.cells().len()).unwrap_or(0);
    let full = |cell: u32| {
        let (x, y) = (cell % columns * size, cell / columns * size);
        let mut all = (0..size).flat_map(|down| (0..size).map(move |over| (x + over, y + down)));
        all.all(|(x, y)| atlas.pixel(x, y)[3] == u8::MAX)
    };
    // The first is nothing, whatever is painted there.
    (0..cells).map(|cell| cell > 0 && full(cell)).collect()
}

/// `layers` of keys, bottom first, with nothing where a tile of one above hides it: of a
/// floor laid in layers a pixel is then painted once, and not once for each (D-718).
fn bared(layers: &[Vec<Key>], solid: &[bool]) -> Vec<Vec<Key>> {
    let mut bared = layers.to_vec();
    let tiles = layers.iter().map(Vec::len).max().unwrap_or(0);
    let mut hidden = vec![false; tiles];
    for keys in bared.iter_mut().rev() {
        for (key, hidden) in keys.iter_mut().zip(&mut hidden) {
            if *hidden {
                *key = crate::key(0);
            }
            let hides = solid.get(usize::from(crate::index(*key))).copied();
            *hidden |= hides.unwrap_or(false) && key[3] & crate::flags::EMPTY == 0;
        }
    }
    bared
}

/// How many pixels down in it the foot of the tile `it` is, if it stands: the foot of
/// its picture, its own small shadow not counted.
fn foot(it: &TileInfo) -> Option<u8> {
    let low = it.bounds.map_or(31, |bounds| bounds.3);
    it.stands.then(|| low.saturating_sub(1).clamp(1, 28))
}

/// The lowest layer that has a tile that stands, and each such tile, where it is.
type Standing = (usize, Vec<Stood>);

/// The lowest of `layers` of keys over `bounds` that has a tile that stands, and each
/// such tile of them all, where it is.
fn standing(bounds: Bounds, layers: &[Vec<Key>], stand: &[Option<u8>]) -> Standing {
    let width = usize::try_from(bounds.width.max(1)).unwrap_or(1);
    let (mut lowest, mut all) = (usize::MAX, Vec::new());
    for (layer, keys) in layers.iter().enumerate() {
        for (at, key) in keys.iter().enumerate() {
            let tile = crate::index(*key);
            let own = stand.get(usize::from(tile)).copied().flatten();
            let Some(foot) = own.filter(|_| key[3] & crate::flags::EMPTY == 0) else {
                continue;
            };
            lowest = lowest.min(layer);
            let (x, y) = ((at % width) as f32, (at / width) as f32);
            all.push((tile, foot, (bounds.x as f32 + x, bounds.y as f32 + y)));
        }
    }
    (lowest, all)
}

/// Draws a scene's keys with a tileset.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    atlas: wgpu::TextureView,
    colors: wgpu::TextureView,
    columns: u32,
    tile_size: u32,
    /// What it draws to.
    format: wgpu::TextureFormat,
    background: wgpu::Color,
    bounds: Bounds,
    /// Each layer's chunks, bottom layer first.
    planes: Vec<Vec<GpuChunk>>,
    /// Each layer's tiles where they are few, drawn a tile at a time
    /// zoomed in, in place of its chunks (D-478): a chunk is looked at by
    /// every pixel of the screen, whatever is on it.
    loose: Vec<Option<Vec<Sprite>>>,
    sprite_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    shadows: Option<wgpu::Buffer>,
    /// What lights it all, if what stands throws shadows (D-599).
    lit: Option<Lit>,
    /// How far down in it the foot of each tile that stands is; the lowest layer any
    /// does on, and each that does.
    stand: Vec<Option<u8>>,
    /// Which cells of the atlas hide all that is under them.
    solid: Vec<bool>,
    standing: Standing,
    sprite_uniform: wgpu::Buffer,
    sprite_group: wgpu::BindGroup,
    /// The sprite instances, grown as needed.
    instances: Option<wgpu::Buffer>,
    overlay_pipeline: wgpu::RenderPipeline,
    /// What text is written in, and the texture its characters are painted into.
    font: Font,
    font_squares: wgpu::Texture,
    overlay_seen: [Seen; 3],
    /// What cuts a frame in two (D-589), while one is.
    slicing: Option<Slicing>,
    /// How bright the picture is, how much contrast it has and how much it is as on a
    /// tube, if not as it is made, and what makes it so (D-625, D-679).
    grade: Option<[f32; 3]>,
    graded: Option<Slicing>,
    /// The overlay's instances, grown as needed (D-93).
    overlay_instances: Option<wgpu::Buffer>,
    /// The pictures of creatures, a cell each (D-559).
    figures: wgpu::Texture,
}

/// What an overlay is drawn by: how it is seen, and all it reads.
struct Seen {
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// The texture the characters are painted into (D-605), all clear.
fn font_squares(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("font"),
        size: wgpu::Extent3d {
            width: crate::font::TEXTURE.0,
            height: crate::font::TEXTURE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// The overlay's pipeline, and three to see it by, over the font (D-93): all of it,
/// and what is on each side of a cut (D-589).
fn overlay_parts(
    device: &wgpu::Device,
    _queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    atlas: &wgpu::TextureView,
    figures: &wgpu::TextureView,
) -> (wgpu::RenderPipeline, [Seen; 3], wgpu::Texture) {
    let font = font_squares(device);
    let squares = font.create_view(&wgpu::TextureViewDescriptor::default());
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("overlay"),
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
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // The tileset's atlas, for things drawn as they are in the
            // world (D-427).
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // The pictures of creatures (D-559).
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let seen = [(); 3].map(|()| {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay view"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&squares),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(atlas),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(figures),
                },
            ],
        });
        Seen { uniform, group }
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("overlay"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(include_str!("overlay.wgsl"), include_str!("smooth.wgsl")).into(),
        ),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("overlay"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes =
        wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Unorm8x4];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("overlay"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: OVERLAY_INSTANCE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, seen, font)
}

/// The bytes of one overlay instance: corner, size, glyph and color.
const OVERLAY_INSTANCE: u64 = 24;

/// The sprites' pipeline, uniform and bind group, over the atlas and the
/// average colors.
fn sprite_parts(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    atlas: &wgpu::TextureView,
    colors: &wgpu::TextureView,
    figures: &wgpu::TextureView,
) -> (
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
    wgpu::Buffer,
    wgpu::BindGroup,
) {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let image = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("sprites"),
        entries: &[
            entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(1, wgpu::ShaderStages::FRAGMENT, image),
            entry(2, wgpu::ShaderStages::FRAGMENT, image),
            entry(3, wgpu::ShaderStages::FRAGMENT, image),
        ],
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprite view"),
        size: 32,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sprites"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(atlas),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(colors),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(figures),
            },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sprites"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(include_str!("sprites.wgsl"), include_str!("smooth.wgsl")).into(),
        ),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sprites"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Uint32, 2 => Float32];
    let cast = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32];
    let made =
        |name: &str, points: (&str, &str), stride: u64, attributes: &[wgpu::VertexAttribute]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(points.0),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(points.1),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
    let pipeline = made("sprites", ("vertex", "fragment"), INSTANCE, &attributes);
    let shadow = made(
        "shadows",
        ("shadow_vertex", "shadow_fragment"),
        SHADOW,
        &cast,
    );
    (pipeline, shadow, uniform, group)
}

/// Each of `layers`' sprites as instance bytes, `blend` of the way from the
/// tick before to now, what walks stepping (D-404), and the range of
/// instances of each layer.
fn instances<'a>(
    layers: impl Iterator<Item = impl Iterator<Item = &'a Sprite>>,
    blend: f32,
) -> (Vec<u8>, Vec<std::ops::Range<u32>>) {
    let mut bytes = Vec::new();
    let mut ranges = Vec::new();
    let mut start = 0u32;
    for layer in layers {
        let mut end = start;
        for sprite in layer {
            end += 1;
            let (x, y) = sprite.at(blend);
            let y = y - sprite.bob(blend);
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.extend(u32::from(sprite.tile).to_le_bytes());
            bytes.extend(sprite.scale.to_le_bytes());
        }
        ranges.push(start..end);
        start = end;
    }
    (bytes, ranges)
}

fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &Image,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let blank = Image {
        width: 1,
        height: 1,
        rgba: vec![0; 4],
    };
    // An empty image (a tileset without tiles) becomes one clear texel.
    let image = if image.width == 0 || image.height == 0 {
        &blank
    } else {
        image
    };
    let size = wgpu::Extent3d {
        width: image.width.max(1),
        height: image.height.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tileset"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * image.width),
            rows_per_image: None,
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The texture the pictures of creatures are in (D-559), all clear.
fn figure_cells(device: &wgpu::Device) -> wgpu::Texture {
    let side = SIDE.unsigned_abs();
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("figures"),
        size: wgpu::Extent3d {
            width: ACROSS * side,
            height: DOWN * side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

impl Renderer {
    /// Prepares the pipeline, the atlas and the average colors for
    /// drawing to targets of `format`.
    #[must_use]
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        tileset: &Tileset,
        atlas: &Image,
        background: (u8, u8, u8),
    ) -> Self {
        // A color a cell of the atlas, which is what a tile's index names
        // (D-243).
        let colors = Image {
            width: u32::try_from(tileset.cells().len()).unwrap_or(1),
            height: 1,
            rgba: tileset
                .cells()
                .iter()
                .flat_map(|t| [t.color.0, t.color.1, t.color.2, t.color.3])
                .collect(),
        };
        let solid = solid(tileset, atlas);
        let atlas = texture(&device, &queue, atlas, wgpu::TextureFormat::Rgba8UnormSrgb);
        let colors = texture(
            &device,
            &queue,
            &colors,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let figures = figure_cells(&device);
        let pictures = figures.create_view(&wgpu::TextureViewDescriptor::default());
        let (sprite_pipeline, shadow_pipeline, sprite_uniform, sprite_group) =
            sprite_parts(&device, format, &atlas, &colors, &pictures);
        let (overlay_pipeline, overlay_seen, font_squares) =
            overlay_parts(&device, &queue, format, &atlas, &pictures);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let image = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tilemap"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, image(wgpu::TextureSampleType::Uint)),
                entry(
                    2,
                    image(wgpu::TextureSampleType::Float { filterable: false }),
                ),
                entry(
                    3,
                    image(wgpu::TextureSampleType::Float { filterable: false }),
                ),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tilemap"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("tilemap.wgsl"), include_str!("smooth.wgsl")).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tilemap"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tilemap"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            device,
            queue,
            pipeline,
            layout,
            atlas,
            colors,
            columns: tileset.columns,
            tile_size: tileset.tile_size,
            format,
            background: wgpu::Color {
                r: linear(background.0),
                g: linear(background.1),
                b: linear(background.2),
                a: 1.0,
            },
            bounds: Bounds::default(),
            planes: Vec::new(),
            loose: Vec::new(),
            sprite_pipeline,
            shadow_pipeline,
            shadows: None,
            lit: None,
            stand: tileset.tiles.iter().map(foot).collect(),
            solid,
            standing: (usize::MAX, Vec::new()),
            sprite_uniform,
            sprite_group,
            instances: None,
            overlay_pipeline,
            overlay_seen,
            font_squares,
            font: Font::default(),
            slicing: None,
            grade: None,
            graded: None,
            overlay_instances: None,
            figures,
        }
    }

    /// Takes the pictures of creatures `pictures` (D-559), each for its cell,
    /// in place of what was there.
    pub fn picture(&self, pictures: &[(u16, Vec<u8>)]) {
        let side = SIDE.unsigned_abs();
        for (cell, rgba) in pictures {
            let (x, y) = corner(*cell);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..self.figures.as_image_copy()
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * side),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Takes tiles of the atlas painted over (D-662), each for its cell, and what
    /// each is from far off.
    pub fn paint(&self, tiles: &[crate::season::Painted]) {
        let side = self.tile_size;
        let write = |view: &wgpu::TextureView, (x, y): (u32, u32), side: u32, rgba: &[u8]| {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..view.texture().as_image_copy()
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * side),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        };
        for (cell, rgba) in tiles {
            let at = crate::season::corner(*cell, self.columns, side);
            write(&self.atlas, at, side, rgba);
            let far = crate::season::average(rgba);
            write(&self.colors, (u32::from(*cell), 0), 1, &far);
        }
    }

    /// Uploads a frame's layers of keys, bottom first, each
    /// `bounds.width` by `bounds.height`, row by row. Textures are made
    /// again only when the bounds or the number of layers change.
    pub fn upload(&mut self, bounds: Bounds, layers: &[Vec<Key>]) {
        if bounds != self.bounds || self.planes.len() != layers.len() {
            self.bounds = bounds;
            let planes = layers
                .iter()
                .map(|_| {
                    chunks(bounds.width, bounds.height, CHUNK)
                        .into_iter()
                        .map(|chunk| self.chunk(chunk))
                        .collect()
                })
                .collect();
            self.planes = planes;
        }
        self.standing = standing(bounds, layers, &self.stand);
        let layers = &bared(layers, &self.solid);
        self.loose = layers.iter().map(|keys| loose(bounds, keys)).collect();
        for (plane, keys) in self.planes.iter_mut().zip(layers) {
            for gpu in plane {
                gpu.chain = chain(
                    gpu.chunk.width,
                    gpu.chunk.height,
                    cut(keys, bounds.width.max(1), gpu.chunk),
                );
                for (mip_level, level) in (0u32..).zip(&gpu.chain) {
                    let all = Rect {
                        min: (0, 0),
                        max: (level.width - 1, level.height - 1),
                    };
                    write_level(&self.queue, &gpu.texture, mip_level, level, all);
                }
            }
        }
    }

    /// Updates the tiles in `changed`, indices into each layer as
    /// [`Renderer::upload`] took them for the current bounds, in every
    /// layer: their key texels, the mip texels above them that change, and
    /// only the rectangles of each level that hold those texels.
    pub fn update(&mut self, layers: &[Vec<Key>], changed: &[usize]) {
        if changed.is_empty() {
            return;
        }
        let bounds = self.bounds;
        self.standing = standing(bounds, layers, &self.stand);
        let layers = &bared(layers, &self.solid);
        for (plane, keys) in self.planes.iter_mut().zip(layers) {
            update_plane(&self.queue, self.bounds.width.max(1), plane, keys, changed);
        }
        self.loose = layers.iter().map(|keys| loose(bounds, keys)).collect();
    }

    /// Takes what lights what is drawn next: what stands throws shadows by it (D-599).
    pub fn light(&mut self, lit: Option<Lit>) {
        self.lit = lit;
    }

    /// Has all it draws from now on be `bright` and have `contrast` of what it is made
    /// with, one of each being as it is made (D-625); and as on a tube of glass, from
    /// none to all (D-679).
    pub fn grade(&mut self, (bright, contrast): (f32, f32), tube: f32) {
        self.grade = Some([bright, contrast, tube]).filter(|&it| it != [1.0, 1.0, 0.0]);
    }

    /// What the picture is drawn to first, if it is graded: as it was, if it is as
    /// large.
    fn toned(&mut self, screen: (u32, u32)) -> Option<Slicing> {
        let [bright, contrast, tube] = self.grade?;
        let had = self.graded.take().filter(|had| had.size == screen);
        let made = || {
            let how = ("graded frame", include_str!("grade.wgsl"), 16);
            Slicing::new(&self.device, self.format, screen, how)
        };
        let graded = had.unwrap_or_else(made);
        // Some three hundred lines to a screen, of whole pixels, and never so fine that
        // they would be a grey.
        let line = (screen.0.min(screen.1) / 300).max(3);
        let words = [bright, contrast, tube, line as f32];
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.queue.write_buffer(&graded.uniform, 0, &bytes);
        Some(graded)
    }

    /// Sends the shadows of what stands of `sprites` and the tiles; how many.
    fn shade(&mut self, sprites: &[Vec<Sprite>], blend: f32) -> u32 {
        let Some(lit) = &self.lit else {
            return 0;
        };
        let all = sprites.iter().flatten();
        let bytes = crate::shadow::shadows(all, &self.standing.1, blend, lit);
        let size = bytes.len() as u64;
        let room = self.shadows.as_ref().map_or(0, wgpu::Buffer::size);
        if room < size {
            self.shadows = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadows"),
                size: size.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.shadows.iter();
        buffer.for_each(|buffer| self.queue.write_buffer(buffer, 0, &bytes));
        (size / SHADOW) as u32
    }

    fn chunk(&self, chunk: Chunk) -> GpuChunk {
        let levels = chain(
            chunk.width,
            chunk.height,
            vec![crate::key(0); usize::try_from(chunk.width * chunk.height).unwrap_or(0)],
        );
        let levels = u32::try_from(levels.len()).unwrap_or(1);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("keys"),
            size: wgpu::Extent3d {
                width: chunk.width,
                height: chunk.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let keys = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tilemap"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&keys),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.atlas),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.colors),
                },
            ],
        });
        GpuChunk {
            chunk,
            texture,
            uniform,
            bind_group,
            levels,
            chain: Vec::new(),
        }
    }

    /// Draws every layer into `target`, the bottom one first: its chunks,
    /// one draw call each, or its tiles, where they are few (D-478); and
    /// each layer's sprites over them, `blend` of the
    /// way from where they were at the tick before to where they are.
    pub fn draw(
        &mut self,
        target: &wgpu::TextureView,
        camera: &Camera,
        screen: (u32, u32),
        (sprites, blend): (&[Vec<Sprite>], f32),
        (decals, floor): (&Overlay, usize),
        (overlay, cut): (&Overlay, Option<Cut<'_>>),
    ) {
        // Graded, all of it is drawn aside first.
        self.graded = self.toned(screen);
        let graded = self.graded.as_ref().map(|graded| graded.view.clone());
        let (seen, target) = (target, graded.as_ref().unwrap_or(target));
        // What lies on the floor, what is over it all, and what is on each side of a
        // cut and over that, in one buffer.
        let none = Overlay::default();
        let [one, two, over] = cut.map_or([&none; 3], |cut| cut.marks);
        let turn = cut.map(|cut| cut.slice.turn);
        let marks = self.marked(screen, [decals, overlay, one, two, over], turn);
        // Cut in two, the frame is drawn aside first.
        self.slicing = self.sliced(screen, cut);
        let aside = self.slicing.as_ref().map(|slicing| slicing.view.clone());
        let shown = target;
        let target = aside.as_ref().unwrap_or(shown);
        // Nothing of the world is seen: nothing of it is painted.
        let bare = overlay.covers() && cut.is_none();
        let shadows = if camera.zoom >= SHADED && !bare {
            self.shade(sprites, blend)
        } else {
            0
        };
        // Under the lowest that stands, a thing or a creature.
        let shaded = self.standing.0.min(floor);
        // Far off, every layer by its mips.
        let near = camera.zoom >= NEAR;
        let tiles = |layer: usize| {
            let few = self.loose.get(layer).filter(|_| near);
            few.and_then(Option::as_deref)
        };
        let layers = (0..self.planes.len().max(sprites.len())).map(|layer| {
            let over = sprites.get(layer).map_or(&[][..], Vec::as_slice);
            tiles(layer).unwrap_or_default().iter().chain(over)
        });
        let (bytes, ranges) = instances(layers, blend);
        let whole: Vec<bool> = (0..self.planes.len())
            .map(|layer| tiles(layer).is_none())
            .collect();
        let size = u64::try_from(bytes.len()).unwrap_or(0);
        if self
            .instances
            .as_ref()
            .is_none_or(|buffer| buffer.size() < size)
        {
            self.instances = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprites"),
                size: size.next_power_of_two().max(INSTANCE),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let instances = self.instances.as_ref().expect("made above");
        self.queue.write_buffer(instances, 0, &bytes);
        let view = [
            screen.0 as f32,
            screen.1 as f32,
            camera.center.0,
            camera.center.1,
            camera.zoom,
            self.columns as f32,
            self.tile_size as f32,
            0.0,
        ];
        let view: Vec<u8> = view.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.queue.write_buffer(&self.sprite_uniform, 0, &view);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        for gpu in self.planes.iter().flatten() {
            let view = [
                screen.0 as f32,
                screen.1 as f32,
                camera.center.0,
                camera.center.1,
                (self.bounds.x + gpu.chunk.x as i32) as f32,
                (self.bounds.y + gpu.chunk.y as i32) as f32,
                gpu.chunk.width as f32,
                gpu.chunk.height as f32,
                camera.zoom,
                gpu.levels as f32,
                self.columns as f32,
                self.tile_size as f32,
            ];
            let bytes: Vec<u8> = view.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.queue.write_buffer(&gpu.uniform, 0, &bytes);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tilemap"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.background),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let empty = 0..0;
            let quads = self.overlay_instances.as_ref();
            let lay = |pass: &mut wgpu::RenderPass<'_>, layer: usize| {
                let lies = quads.filter(|_| layer == floor && !marks[0].is_empty());
                lies.into_iter().for_each(|quads| {
                    pass.set_pipeline(&self.overlay_pipeline);
                    pass.set_bind_group(0, &self.overlay_seen[0].group, &[]);
                    pass.set_vertex_buffer(0, quads.slice(..));
                    pass.draw(0..4, marks[0].clone());
                });
            };
            for (layer, plane) in self.planes.iter().enumerate().filter(|_| !bare) {
                let cast = self
                    .shadows
                    .iter()
                    .filter(|_| layer == shaded && shadows > 0);
                cast.for_each(|cast| {
                    pass.set_pipeline(&self.shadow_pipeline);
                    pass.set_bind_group(0, &self.sprite_group, &[]);
                    pass.set_vertex_buffer(0, cast.slice(..));
                    pass.draw(0..4, 0..shadows);
                });
                lay(&mut pass, layer);
                pass.set_pipeline(&self.pipeline);
                for gpu in plane.iter().filter(|_| whole[layer]) {
                    pass.set_bind_group(0, &gpu.bind_group, &[]);
                    pass.draw(0..3, 0..1);
                }
                let range = ranges.get(layer).unwrap_or(&empty);
                if !range.is_empty() {
                    pass.set_pipeline(&self.sprite_pipeline);
                    pass.set_bind_group(0, &self.sprite_group, &[]);
                    pass.set_vertex_buffer(0, instances.slice(..));
                    pass.draw(0..4, range.clone());
                }
            }
            if !bare {
                lay(&mut pass, self.planes.len());
            }
        }
        self.draw_overlay(&mut encoder, target, &marks[1], 0);
        if let Some(slicing) = &self.slicing {
            slicing.draw(&mut encoder, shown);
            for (nth, seen) in [(2, 1), (3, 2), (4, 0)] {
                self.draw_overlay(&mut encoder, shown, &marks[nth], seen);
            }
        }
        self.graded
            .iter()
            .for_each(|graded| graded.draw(&mut encoder, seen));
        self.queue.submit([encoder.finish()]);
    }

    /// Sends the quads of `overlays`, for a screen of so many pixels, cut in two the
    /// way `turn` if it is: which of them are of each.
    fn marked(
        &mut self,
        screen: (u32, u32),
        overlays: [&Overlay; 5],
        turn: Option<f32>,
    ) -> [std::ops::Range<u32>; 5] {
        let bytes: Vec<u8> = overlays
            .iter()
            .flat_map(|overlay| crate::overlay::instances(overlay, &mut self.font))
            .collect();
        for ((x, y), side, texels) in self.font.fresh() {
            let mut to = self.font_squares.as_image_copy();
            to.origin = wgpu::Origin3d { x, y, z: 0 };
            self.queue.write_texture(
                to,
                &texels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
        let mut from = 0;
        let ranges = overlays.map(|overlay| {
            let first = from;
            from += u32::try_from(overlay.quads().len()).unwrap_or(0);
            first..from
        });
        if from == 0 {
            return ranges;
        }
        let size = u64::try_from(bytes.len()).unwrap_or(0);
        if self
            .overlay_instances
            .as_ref()
            .is_none_or(|buffer| buffer.size() < size)
        {
            self.overlay_instances = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("overlay"),
                size: size.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let instances = self.overlay_instances.as_ref().expect("made above");
        self.queue.write_buffer(instances, 0, &bytes);
        // All of it is seen; or what is over the cut, turned the one way or the other.
        let middle = (screen.0 as f32 / 2.0, screen.1 as f32 / 2.0);
        let half = std::f32::consts::PI;
        let seen = [None, turn.map(|turn| turn + half), turn];
        for (seen, turn) in self.overlay_seen.iter().zip(seen) {
            let least = turn.map_or(f32::MIN, |turn| {
                middle.1 * turn.cos() - middle.0 * turn.sin()
            });
            let view = [
                screen.0 as f32,
                screen.1 as f32,
                0.0,
                0.0,
                self.columns as f32,
                self.tile_size as f32,
                turn.unwrap_or(0.0),
                least,
            ];
            let view: Vec<u8> = view.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.queue.write_buffer(&seen.uniform, 0, &view);
        }
        ranges
    }

    /// What cuts a frame of `screen` pixels as `cut` has it: as it was, if it is as
    /// large; none, with no cut.
    fn sliced(&mut self, screen: (u32, u32), cut: Option<Cut<'_>>) -> Option<Slicing> {
        let cut = cut?;
        let had = self.slicing.take().filter(|had| had.size == screen);
        let slicing = had.unwrap_or_else(|| {
            let how = ("cut frame", include_str!("slice.wgsl"), 112);
            Slicing::new(&self.device, self.format, screen, how)
        });
        let bytes = cut.slice.bytes(screen);
        self.queue.write_buffer(&slicing.uniform, 0, &bytes);
        Some(slicing)
    }

    /// Draws the quads `range` over what is on `target` (D-93).
    fn draw_overlay(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        range: &std::ops::Range<u32>,
        seen: usize,
    ) {
        let instances = self.overlay_instances.as_ref();
        let Some(instances) = instances.filter(|_| !range.is_empty()) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.overlay_pipeline);
        pass.set_bind_group(0, &self.overlay_seen[seen].group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw(0..4, range.clone());
    }
}

/// How a frame is cut in two (D-589).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slice {
    /// Which way the cut runs, and for how many seconds it has.
    pub turn: f32,
    pub age: f32,
    /// How far each half is slid along it, and half of what is between them, in
    /// pixels.
    pub slid: f32,
    pub gap: f32,
    /// How far in the fields of colour are, how white it all is, and how far along
    /// the blade is, each from none to all; and how wide that is, in pixels.
    pub field: f32,
    pub flash: f32,
    pub blade: f32,
    pub wide: f32,
    /// Each half's colour by the cut and at its edge.
    pub colors: [[[u8; 3]; 2]; 2],
}

impl Slice {
    fn bytes(&self, screen: (u32, u32)) -> Vec<u8> {
        let mut words = vec![
            screen.0 as f32,
            screen.1 as f32,
            self.turn,
            self.age,
            self.slid,
            self.gap,
            self.field,
            self.flash,
            self.blade,
            self.wide,
            0.0,
            0.0,
        ];
        for [r, g, b] in self.colors.iter().flatten() {
            words.extend([*r, *g, *b, 255].map(|part| f32::from(part) / 255.0));
        }
        words.iter().flat_map(|word| word.to_le_bytes()).collect()
    }
}

/// A frame cut in two, and what is drawn over it then: over the one half, over the
/// other, each seen on its own side alone, and over it all.
#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub slice: Slice,
    pub marks: [&'a Overlay; 3],
}

/// What cuts a frame, or grades it: the picture that is drawn to first, and how it
/// then is drawn.
struct Slicing {
    size: (u32, u32),
    view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

impl Slicing {
    /// Called `name`, drawn by the shader `source`, which is told so many bytes.
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        (name, source, bytes): (&str, &str, u64),
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(name),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(name),
            size: bytes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(name),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            size,
            view,
            uniform,
            group,
            pipeline,
        }
    }

    /// Draws the frame onto `target`, cut.
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cut"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Opens a GPU without a window, for screenshots and tests.
///
/// # Errors
///
/// No adapter or device.
pub fn headless() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let request = instance.request_adapter(&wgpu::RequestAdapterOptions::default());
    let adapter = pollster::block_on(request).map_err(text)?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).map_err(text)
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// What to draw in one frame: layers of keys, bottom first, and each
/// layer's sprites.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a> {
    /// Each layer's keys, row by row.
    pub keys: &'a [Vec<Key>],
    /// Each layer's sprites.
    pub sprites: &'a [Vec<Sprite>],
    /// The pictures of creatures among them, each with its cell (D-559).
    pub pictures: &'a [(u16, Vec<u8>)],
    /// What lies on the floor, and the layer it is drawn just under (D-573).
    pub decals: (&'a Overlay, usize),
    /// What lights it, if what stands throws shadows (D-599).
    pub lit: Option<&'a Lit>,
    /// What is drawn over it all (D-93).
    pub overlay: &'a Overlay,
    /// How all of that is cut in two, if it is (D-589).
    pub cut: Option<Cut<'a>>,
}

/// Draws layers of keys, bottom first, each with its sprites where they
/// are now, into an image of `size` pixels, without a window.
///
/// # Errors
///
/// No GPU.
pub fn render_offscreen(
    tileset: &Tileset,
    atlas: &Image,
    background: (u8, u8, u8),
    bounds: Bounds,
    layers: Layers<'_>,
    camera: &Camera,
    size: (u32, u32),
) -> Result<Image, String> {
    let (device, queue) = headless()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(
        device.clone(),
        queue.clone(),
        format,
        tileset,
        atlas,
        background,
    );
    renderer.upload(bounds, layers.keys);
    renderer.picture(layers.pictures);
    renderer.light(layers.lit.cloned());
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    renderer.draw(
        &target.create_view(&wgpu::TextureViewDescriptor::default()),
        camera,
        size,
        (layers.sprites, 1.0),
        layers.decals,
        (layers.overlay, layers.cut),
    );
    read(&device, &queue, &target, size)
}

/// The pixels of `target`, of `size`.
fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
    size: (u32, u32),
) -> Result<Image, String> {
    let row = (4 * size.0).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot"),
        size: u64::from(row * size.1),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("screenshot"),
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(text)?;
    let mapped = buffer.get_mapped_range(..).map_err(text)?;
    let mut rgba = Vec::new();
    for y in 0..size.1 {
        let start = usize::try_from(y * row).unwrap_or(usize::MAX);
        rgba.extend_from_slice(&mapped[start..start + usize::try_from(4 * size.0).unwrap_or(0)]);
    }
    Ok(Image {
        width: size.0,
        height: size.1,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_as_bright_and_has_the_contrast_asked_for() {
        // D-625: a frame of one grey, lighter than the middle one.
        let (device, queue) = headless().unwrap();
        let tileset = crate::tileset::Tileset {
            tile_size: 1,
            columns: 1,
            image: String::new(),
            tiles: vec![],
            groups: std::collections::BTreeMap::new(),
        };
        let atlas = Image {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (d, q) = (device.clone(), queue.clone());
        let mut renderer = Renderer::new(d, q, format, &tileset, &atlas, (160, 160, 160));
        let mut shown = |grade: (f32, f32), tube: f32, size: (u32, u32)| {
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            renderer.grade(grade, tube);
            let camera = Camera {
                center: (0.0, 0.0),
                zoom: 1.0,
            };
            let none = Overlay::default();
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            renderer.draw(&view, &camera, size, (&[], 1.0), (&none, 0), (&none, None));
            read(&device, &queue, &target, size).unwrap()
        };
        // D-679: on a tube hardly another picture, each third row the lightest and none
        // far off, and darker in the corners.
        let tube = shown((1.0, 1.0), 1.0, (90, 90));
        let red = |x: u32, y: u32| i32::from(tube.pixel(x, y)[0]);
        assert!(red(45, 45) > red(45, 46) && red(45, 48) > red(45, 47));
        let all = (0..90).flat_map(|y| (0..90).map(move |x| (x, y)));
        assert!(all.clone().all(|(x, y)| (160 - red(x, y)).abs() < 20));
        assert!((160 - red(45, 46)).abs() < 5 && red(0, 0) < red(45, 45) - 8);
        let mut grey = |grade: (f32, f32), size: (u32, u32)| shown(grade, 0.0, size).pixel(1, 1)[0];
        let plain = grey((1.0, 1.0), (4, 4));
        assert_eq!(plain, 160);
        let near = |got: u8, want: f32| (f32::from(got) - want).abs() < 4.0;
        assert!(near(grey((0.5, 1.0), (4, 4)), 80.0));
        assert!(near(grey((1.5, 1.0), (4, 4)), 240.0));
        // Farther from the middle grey, and nearer to it; on another screen too.
        assert!(near(grey((1.0, 1.5), (8, 4)), 176.0));
        assert!(near(grey((1.0, 0.5), (8, 4)), 144.0));
        assert_eq!(grey((1.0, 1.0), (8, 4)), 160);
    }

    #[test]
    fn what_is_behind_a_picture_and_what_ties_two_are_drawn_by_the_shader() {
        // D-676, D-677.
        let tileset = crate::tileset::Tileset {
            tile_size: 1,
            columns: 1,
            image: String::new(),
            tiles: vec![],
            groups: std::collections::BTreeMap::new(),
        };
        let atlas = Image {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        let size = (200, 120);
        let drawn = |overlay: &Overlay| {
            let none = Overlay::default();
            let layers = Layers {
                keys: &[],
                sprites: &[],
                pictures: &[],
                decals: (&none, 0),
                lit: None,
                overlay,
                cut: None,
            };
            let camera = Camera {
                center: (0.0, 0.0),
                zoom: 1.0,
            };
            let (black, none) = ((0, 0, 0), Bounds::default());
            render_offscreen(&tileset, &atlas, black, none, layers, &camera, size).unwrap()
        };
        let lit = |image: &Image| image.rgba.chunks(4).filter(|it| it[0] > 100).count();
        // Each pattern is another, and about half of all or less is of it.
        let pattern = |kind: u8, gone: f32| {
            let mut overlay = Overlay::default();
            let all = ((0.0, 0.0), (200.0, 120.0));
            overlay.pattern(all, [255; 4], kind, (40.0, gone));
            drawn(&overlay)
        };
        for kind in 0..crate::overlay::PATTERNS {
            let image = pattern(kind, 0.0);
            assert!((1500..14000).contains(&lit(&image)), "{kind}");
            assert_ne!(image, pattern((kind + 1) % 5, 0.0));
            // Gone a whole step, it is as it was: nothing leaps.
            let (almost, apart) = (pattern(kind, 0.999), image.rgba.iter());
            let apart = apart
                .zip(&almost.rgba)
                .filter(|it| it.0.abs_diff(*it.1) > 90);
            assert!(apart.count() < 1500, "{kind} leaps");
        }
        // A tie is along the way between its ends, whichever way that is, as far as it
        // has come, and nowhere else.
        for (from, to) in [
            ((20.0, 20.0), (180.0, 100.0)),
            ((180.0, 20.0), (20.0, 100.0)),
            ((180.0, 100.0), (20.0, 20.0)),
        ] {
            for ill in [true, false] {
                let mut overlay = Overlay::default();
                let tie = crate::overlay::Tie {
                    ill,
                    strong: 1.0,
                    unit: 2.0,
                    share: 0.5,
                    beat: 8,
                };
                overlay.tie((from, to), [255, 160, 100], tie);
                let image = drawn(&overlay);
                let near = |(x, y): (f32, f32)| {
                    let about = (-9..=9).flat_map(|dx| (-9..=9).map(move |dy| (dx, dy)));
                    let at = |by: i32, at: f32| (at as i32 + by) as u32;
                    about
                        .map(|(dx, dy)| image.pixel(at(dx, x), at(dy, y))[0])
                        .max()
                };
                let along = |share: f32| {
                    let on = |a: f32, b: f32| a + (b - a) * share;
                    (on(from.0, to.0), on(from.1, to.1))
                };
                assert!(near(along(0.25)) > Some(90), "{ill} {from:?}");
                assert!(near(along(0.8)) < Some(20), "{ill} {from:?}");
            }
        }
    }

    /// After any sequence of updates, every chunk's chain equals one built
    /// from scratch.
    #[test]
    fn updates_match_a_full_upload() {
        let (device, queue) = headless().unwrap();
        let tileset = crate::tileset::Tileset {
            tile_size: 1,
            columns: 1,
            image: String::new(),
            tiles: vec![],
            groups: std::collections::BTreeMap::new(),
        };
        let atlas = Image {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut renderer = Renderer::new(device, queue, format, &tileset, &atlas, (0, 0, 0));
        // Two chunks: 2049 tiles across, 3 down.
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: CHUNK + 1,
            height: 3,
        };
        let count = usize::try_from(bounds.width * bounds.height).unwrap();
        let mut keys: Vec<Key> = (0..count)
            .map(|i| crate::key(u16::try_from(i % 3).unwrap()))
            .collect();
        renderer.upload(bounds, &[keys.clone(), keys.clone()]);
        for round in 0..4u16 {
            let changed: Vec<usize> = (0..count)
                .filter(|i| i % 7 == usize::from(round))
                .chain([count - 1])
                .collect();
            for &i in &changed {
                keys[i] = crate::key(5 + round);
            }
            renderer.update(&[keys.clone(), keys.clone()], &changed);
            for gpu in renderer.planes.iter().flatten() {
                let fresh = chain(
                    gpu.chunk.width,
                    gpu.chunk.height,
                    cut(&keys, bounds.width, gpu.chunk),
                );
                assert_eq!(gpu.chain, fresh, "round {round}");
            }
        }
        renderer.update(&[keys.clone()], &[]);
        renderer.update(&[keys], &[usize::MAX]);
    }

    #[test]
    fn what_a_tile_above_hides_is_left_out_and_what_shows_through_is_not() {
        // D-718: of the cells, the first is nothing, the second full, the third has a
        // pixel seen through.
        let named = |index: u32| crate::tileset::TileInfo {
            name: format!("tile-{index}"),
            color: (50, 100, 150, 255),
            cell: None,
            bounds: None,
            stands: false,
        };
        let tileset = Tileset {
            tile_size: 2,
            columns: 2,
            image: String::new(),
            tiles: (0..3).map(named).collect(),
            groups: std::collections::BTreeMap::new(),
        };
        let mut atlas = Image {
            width: 4,
            height: 4,
            rgba: vec![255; 64],
        };
        // The one at the top right of the third, which is below the first.
        atlas.rgba[(2 * 4 + 1) * 4 + 3] = 254;
        let solid = solid(&tileset, &atlas);
        assert_eq!(solid, [false, true, false]);
        let of = |tiles: [u16; 4]| tiles.map(crate::key).to_vec();
        let mut above = of([1, 2, 0, 1]);
        above[3][3] = crate::flags::EMPTY;
        let layers = [of([2, 1, 1, 1]), above.clone()];
        assert_eq!(bared(&layers, &solid), [of([0, 1, 1, 1]), above]);
    }

    #[test]
    fn a_layer_of_few_tiles_is_drawn_a_tile_at_a_time_and_looks_the_same() {
        // D-478.
        let (device, queue) = headless().unwrap();
        // Four tiles of four pixels, a color and an opacity to a pixel; the
        // first is nothing.
        let named = |index: u32| crate::tileset::TileInfo {
            name: format!("tile-{index}"),
            color: (50, 100, 150, 255),
            cell: None,
            bounds: None,
            stands: false,
        };
        let tileset = Tileset {
            tile_size: 4,
            columns: 4,
            image: String::new(),
            tiles: (0..4).map(named).collect(),
            groups: std::collections::BTreeMap::new(),
        };
        let pixel = |i: u32| {
            let byte = |salt: u32| u8::try_from((i * salt + 40) % 256).unwrap();
            [
                byte(37),
                byte(91),
                byte(13),
                if i.is_multiple_of(5) { 0 } else { 255 },
            ]
        };
        let atlas = Image {
            width: 16,
            height: 4,
            rgba: (0..64).flat_map(pixel).collect(),
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (d, q) = (device.clone(), queue.clone());
        let mut renderer = Renderer::new(d, q, format, &tileset, &atlas, (12, 14, 20));
        let bounds = Bounds {
            x: -3,
            y: 2,
            width: 12,
            height: 9,
        };
        // The ground, all of it; a few things; nothing; and a few more.
        let layer =
            |of: &dyn Fn(u16) -> u16| -> Vec<Key> { (0..108).map(|i| crate::key(of(i))).collect() };
        let mut layers = vec![
            layer(&|i| 1 + i % 2),
            layer(&|i| if i % 7 == 0 { 3 } else { 0 }),
            layer(&|_| 0),
            layer(&|i| if i % 11 < 2 { 2 } else { 0 }),
        ];
        renderer.upload(bounds, &layers);
        let few = |renderer: &Renderer| -> Vec<Option<usize>> {
            let count = |tiles: &Option<Vec<Sprite>>| tiles.as_ref().map(Vec::len);
            renderer.loose.iter().map(count).collect()
        };
        assert_eq!(few(&renderer), [None, Some(16), Some(0), Some(20)]);
        let size = (160, 120);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        // A sprite between the things and what is over them.
        let sprite = Sprite {
            tile: 1,
            from: (1.5, 4.0),
            to: (1.5, 4.0),
            scale: 1.0,
            offset: (0.0, 0.0),
            hop: (0.0, 0.0),
            still: false,
        };
        let sprites = [vec![], vec![sprite]];
        let alike = |renderer: &mut Renderer, camera: Camera| {
            let image = |renderer: &mut Renderer| {
                let view = target.create_view(&wgpu::TextureViewDescriptor::default());
                renderer.draw(
                    &view,
                    &camera,
                    size,
                    (&sprites, 1.0),
                    (&Overlay::default(), 0),
                    (&Overlay::default(), None),
                );
                read(&device, &queue, &target, size).unwrap()
            };
            let drawn = image(renderer);
            let loose = std::mem::replace(&mut renderer.loose, vec![None; 4]);
            let whole = image(renderer);
            renderer.loose = loose;
            // But for a pixel here and there that is as near to two edges: where in
            // a tile it is is reckoned from the tile in the one, and from the chunk in
            // the other.
            let pairs = drawn.rgba.iter().zip(&whole.rgba);
            let apart = pairs.filter(|(one, other)| one.abs_diff(**other) > 2);
            assert!(
                apart.count() * 500 < drawn.rgba.len(),
                "not alike at {camera:?}"
            );
            assert!(drawn.rgba.chunks(4).any(|p| p != [12, 14, 20, 255]));
        };
        for zoom in [1.0, 3.0, 8.0, 12.5, 16.0] {
            for center in [(3.0, 6.5), (0.2, 4.7)] {
                alike(&mut renderer, Camera { center, zoom });
            }
        }
        // Changed, it is told again how many there are.
        layers[2][5] = crate::key(3);
        layers[1][..60].fill(crate::key(3));
        renderer.update(&layers, &(0..60).collect::<Vec<_>>());
        assert_eq!(few(&renderer), [None, None, Some(1), Some(20)]);
        let camera = Camera {
            center: (3.0, 6.5),
            zoom: 8.0,
        };
        alike(&mut renderer, camera);
        // Tiles turned by flags are drawn whole, and those that say they are
        // nothing not at all.
        let [low, high, variant, _] = crate::key(2);
        let mut keys = layers[2].clone();
        keys[7] = [low, high, variant, crate::flags::EMPTY];
        assert_eq!(loose(bounds, &keys).map(|tiles| tiles.len()), Some(1));
        keys[8] = [low, high, variant, crate::flags::ROTATE];
        assert!(loose(bounds, &keys).is_none());
    }

    #[test]
    fn stairs_are_cut_aslant_and_what_stands_alone_is_left_as_it_was_painted() {
        // D-637: a slope of stairs in a tile of eight pixels, and one pixel alone in
        // its light half.
        let tileset = Tileset {
            tile_size: 8,
            columns: 1,
            image: String::new(),
            tiles: vec![],
            groups: std::collections::BTreeMap::new(),
        };
        let dark = |x: u32, y: u32| x + y > 8 || (x, y) == (2, 2);
        let paint = |i: u32| {
            if dark(i % 8, i / 8) {
                [20, 20, 30, 255]
            } else {
                [240, 230, 200, 255]
            }
        };
        let atlas = Image {
            width: 8,
            height: 16,
            rgba: (0..128_u32)
                .flat_map(|i| paint(i.saturating_sub(64)))
                .collect(),
        };
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let none = Overlay::default();
        let layers = Layers {
            keys: &[vec![crate::key(1)]],
            sprites: &[],
            pictures: &[],
            decals: (&none, 0),
            lit: None,
            overlay: &none,
            cut: None,
        };
        // Each pixel of the art is eight of the screen's.
        let camera = Camera {
            center: (0.5, 0.5),
            zoom: 64.0,
        };
        let back = (0, 0, 0);
        let image = render_offscreen(&tileset, &atlas, back, bounds, layers, &camera, (64, 64));
        let image = image.unwrap();
        let red = |x: u32, y: u32| image.pixel(x, y)[0];
        // Of the light pixel (4, 4) the corner by the dark is cut, and of the dark one
        // beside it that by the light; their middles are as painted.
        assert_eq!((red(35, 35), red(44, 35)), (240, 20));
        assert!(red(39, 39) < 40, "{}", red(39, 39));
        assert!(red(40, 32) > 200, "{}", red(40, 32));
        // The one alone keeps its corners.
        for (x, y) in [(16, 16), (23, 16), (16, 23), (23, 23)] {
            assert_eq!(red(x, y), 20);
        }
        assert_eq!((red(15, 15), red(24, 24)), (240, 240));
    }

    #[test]
    fn converts_srgb_to_linear_light() {
        assert_eq!(linear(0), 0.0);
        assert!((linear(255) - 1.0).abs() < 1e-9);
        assert_eq!(text("no adapter"), "no adapter");
    }
}

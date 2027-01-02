// One tilemap chunk, drawn with one full-screen triangle (D-20, D-21).
//
// Zoomed in, each pixel finds its tile's key and samples the tile's
// pixel from the atlas. Zoomed out past two pixels a tile, it reads a
// smaller mip level of the keys and draws that tile's average color.
// Output is premultiplied alpha over the cleared background.

struct View {
    // Screen size in pixels, then the tile at the screen's center.
    screen_center: vec4<f32>,
    // The chunk's first tile, then its size in tiles.
    chunk: vec4<f32>,
    // Pixels per tile, mip levels, atlas columns, tile size in pixels.
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var keys: texture_2d<u32>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var colors: texture_2d<f32>;

const FLIP_X: u32 = 1u;
const FLIP_Y: u32 = 2u;
const ROTATE: u32 = 4u;
const EMPTY: u32 = 8u;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn tile_index(key: vec4<u32>) -> u32 {
    if ((key.a & EMPTY) != 0u) {
        return 0u;
    }
    return key.r | (key.g << 8u);
}

// A pixel of a picture of the atlas, for `smoothed`.
fn art(cell: vec4<i32>, at: vec2<i32>) -> vec4<f32> {
    return textureLoad(atlas, cell.xy + at, 0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let screen = view.screen_center.xy;
    let zoom = view.params.x;
    let world = view.screen_center.zw + (position.xy - screen * 0.5) / zoom;
    let local = world - view.chunk.xy;
    if (local.x < 0.0 || local.y < 0.0 || local.x >= view.chunk.z || local.y >= view.chunk.w) {
        discard;
    }
    let tile = vec2<i32>(floor(local));
    if (zoom >= 2.0) {
        let key = textureLoad(keys, tile, 0);
        let index = tile_index(key);
        if (index == 0u) {
            discard;
        }
        var inside = local - floor(local);
        if ((key.a & FLIP_X) != 0u) {
            inside.x = 1.0 - inside.x;
        }
        if ((key.a & FLIP_Y) != 0u) {
            inside.y = 1.0 - inside.y;
        }
        if ((key.a & ROTATE) != 0u) {
            inside = vec2<f32>(inside.y, 1.0 - inside.x);
        }
        let size = view.params.w;
        let columns = u32(view.params.z);
        let origin = vec2<u32>(index % columns, index / columns) * u32(size);
        let at = clamp(inside * size, vec2<f32>(0.0), vec2<f32>(size - 0.001));
        return smoothed(vec4<i32>(vec2<i32>(origin), i32(size), 0), at, size / zoom);
    }
    // The level whose texels are about a pixel each.
    let level = clamp(i32(floor(log2(1.0 / zoom))), 0, i32(view.params.y) - 1);
    // The last texel of an odd row or column also covers the leftover
    // tile, so clamp to the level's size.
    let size = vec2<i32>(textureDimensions(keys, level));
    let key = textureLoad(keys, min(tile >> vec2<u32>(u32(level)), size - 1), level);
    let index = tile_index(key);
    if (index == 0u) {
        discard;
    }
    return textureLoad(colors, vec2<i32>(i32(index), 0), 0);
}

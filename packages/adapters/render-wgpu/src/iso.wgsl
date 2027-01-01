// The world isometric (D-597): the ground, each tile of it a quad, laid in its plane
// and blocks raised from it; what stands on it, each a picture stood up where it
// stands; the shadows it casts; and the dark.
//
// What a pixel shows is known by how high above the ground it is: looking down at the
// world, of two things on a line of sight the higher is the nearer. So that is the
// depth, for ground, blocks and pictures alike; and it is kept in a picture of its own,
// by which the dark knows where on the ground each pixel is.

struct View {
    // Screen size in pixels, then the tile at the screen's center.
    screen_center: vec4<f32>,
    // Pixels per tile, the columns of the atlas and of the view's own, and the height of a
    // block.
    params: vec4<f32>,
    // The first corner the light is told of at, and how many there are.
    lights: vec4<f32>,
    // How dark it is without light, if at all.
    dark: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var own: texture_2d<f32>;
@group(0) @binding(3) var figures: texture_2d<f32>;

const ACROSS: f32 = 0.70710678;
const DOWN: f32 = 0.40824829;
const UP: f32 = 0.81649658;
// The highest there is.
const MOST: f32 = 8.0;

fn clip(pixel: vec2<f32>, depth: f32) -> vec4<f32> {
    let screen = view.screen_center.xy;
    return vec4<f32>(pixel.x / screen.x * 2.0 - 1.0, 1.0 - pixel.y / screen.y * 2.0, depth, 1.0);
}

// The pixel of a place, so many tiles above the ground.
fn pixel_of(at: vec2<f32>, up: f32) -> vec2<f32> {
    let off = at - view.screen_center.zw;
    let to = vec2<f32>((off.x - off.y) * ACROSS, (off.x + off.y) * DOWN - up * UP);
    return to * view.params.x + view.screen_center.xy * 0.5;
}

// The place a pixel shows, so many tiles above the ground.
fn place_of(pixel: vec2<f32>, up: f32) -> vec2<f32> {
    let off = (pixel - view.screen_center.xy * 0.5) / view.params.x + vec2<f32>(0.0, up * UP);
    let half_ = vec2<f32>(off.x / ACROSS, off.y / DOWN) * 0.5;
    return view.screen_center.zw + vec2<f32>(half_.y + half_.x, half_.y - half_.x);
}

struct Shown {
    @location(0) color: vec4<f32>,
    @location(1) high: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// How high a pixel is, in two bytes.
fn told(up: f32) -> vec4<f32> {
    let share = clamp(up / MOST, 0.0, 1.0) * 255.0;
    return vec4<f32>(floor(share) / 255.0, fract(share), 1.0, 1.0);
}

// ---- The ground --------------------------------------------------------------

struct Tile {
    @builtin(position) position: vec4<f32>,
    // Where in its picture, and how high it is.
    @location(0) local: vec2<f32>,
    @location(1) up: f32,
    @location(2) @interpolate(flat) tile: u32,
    @location(3) @interpolate(flat) side: u32,
}

const TOP: u32 = 1u;
const SOUTH: u32 = 2u;
const EAST: u32 = 3u;

// `tile` is its picture, a tile's number, of the view's own if the highest bit but one
// is set; and `side` what it is: the ground, the top of a block, or its south or its
// east side, each drawn as the slanting shape it is seen as.
@vertex
fn ground_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) tile: vec2<u32>,
) -> Tile {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let high = view.params.w;
    var on = corner;
    var up = 0.0;
    var local = corner;
    if (tile.y == TOP) {
        up = high;
    } else if (tile.y >= SOUTH) {
        // Its picture's last fourteen rows.
        up = high * (1.0 - corner.y);
        local.y = (18.0 + 14.0 * corner.y) / 32.0;
        on = vec2<f32>(corner.x, 1.0);
        if (tile.y == EAST) {
            on = vec2<f32>(1.0, 1.0 - corner.x);
        }
    }
    var out: Tile;
    out.position = clip(pixel_of(at + on, up), up / MOST);
    out.local = local;
    out.up = up;
    out.tile = tile.x;
    out.side = tile.y;
    return out;
}

fn of_tile(tile: u32, inside: vec2<f32>) -> vec4<f32> {
    let pixel = vec2<u32>(min(floor(clamp(inside, vec2<f32>(0.0), vec2<f32>(1.0)) * 32.0), vec2<f32>(31.0)));
    let number = tile & 0xffffu;
    if ((tile & 0x40000000u) != 0u) {
        let columns = u32(view.params.z);
        let from_ = vec2<u32>(number % columns, number / columns) * 32u;
        return textureLoad(own, vec2<i32>(from_ + pixel), 0);
    }
    let columns = u32(view.params.y);
    let from_ = vec2<u32>(number % columns, number / columns) * 32u;
    return textureLoad(atlas, vec2<i32>(from_ + pixel), 0);
}

struct Lain {
    @location(0) color: vec4<f32>,
    @location(1) high: vec4<f32>,
}

@fragment
fn ground_fragment(in: Tile) -> Lain {
    var color = of_tile(in.tile, in.local);
    if (color.a == 0.0) {
        discard;
    }
    // The light falls from the left.
    if (in.side == EAST) {
        color = vec4<f32>(color.rgb * vec3<f32>(0.62, 0.58, 0.7), color.a);
    }
    var out: Lain;
    out.color = vec4<f32>(color.rgb * color.a, color.a);
    out.high = told(in.up);
    return out;
}

// ---- What stands on it -------------------------------------------------------

struct Stood {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    // Where its picture is, and how large.
    @location(1) @interpolate(flat) rect: vec4<u32>,
    @location(2) @interpolate(flat) of_: u32,
    // The row of the screen it stands at; of a shadow, how dark it is.
    @location(3) @interpolate(flat) foot: f32,
}

fn picture(in_rect: vec4<u32>, of_: u32, local: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(in_rect.zw);
    let pixel = vec2<i32>(in_rect.xy) + vec2<i32>(clamp(floor(local), vec2<f32>(0.0), size - 1.0));
    if (of_ == 0u) {
        return textureLoad(own, pixel, 0);
    }
    if (of_ == 1u) {
        return textureLoad(atlas, pixel, 0);
    }
    return textureLoad(figures, pixel, 0);
}

// `lift` is how high above the ground it is, and how large its picture is.
@vertex
fn stand_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) lift: vec2<f32>,
    @location(2) rect: vec4<u32>,
    @location(3) foot: vec2<i32>,
    @location(4) of_: u32,
) -> Stood {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let size = vec2<f32>(rect.zw);
    let each = view.params.x / 32.0 * lift.y;
    let stands = pixel_of(at, 0.0);
    let to = pixel_of(at, lift.x) + (corner * size - vec2<f32>(foot)) * each;
    var out: Stood;
    out.position = clip(to, 0.0);
    out.local = corner * size;
    out.rect = rect;
    out.of_ = of_;
    out.foot = stands.y;
    return out;
}

@fragment
fn stand_fragment(in: Stood) -> Shown {
    let color = picture(in.rect, in.of_, in.local);
    // Its own shadow is not its.
    if (color.a < 0.7) {
        discard;
    }
    let up = max((in.foot - in.position.y) / (UP * view.params.x), 0.0);
    var out: Shown;
    out.color = vec4<f32>(color.rgb, 1.0);
    out.high = told(up);
    // Over the ground it stands on, however low.
    out.depth = clamp((up + 0.004) / MOST, 0.0, 1.0);
    return out;
}

// `way` is where the light throws it, how long by how high, and `much` how dark.
@vertex
fn shadow_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) lift: vec2<f32>,
    @location(2) rect: vec4<u32>,
    @location(3) foot: vec2<i32>,
    @location(4) of_: u32,
    @location(5) way: vec2<f32>,
    @location(6) much: f32,
) -> Stood {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let size = vec2<f32>(rect.zw);
    let off = (corner * size - vec2<f32>(foot)) / 32.0 * lift.y;
    let long = max(length(way), 0.0001);
    let aside = vec2<f32>(-way.y, way.x) / long;
    // What is toward the viewer of its foot is under it.
    let up = max(-off.y / UP + lift.x, -0.12);
    let to = pixel_of(at + aside * off.x + way * up, 0.0);
    var out: Stood;
    out.position = clip(to, 0.0);
    out.local = corner * size;
    out.rect = rect;
    out.of_ = of_;
    out.foot = much;
    return out;
}

struct Shaded {
    @location(0) color: vec4<f32>,
    // Nothing, which leaves how high it is as it was: in a browser all that is drawn to
    // at once is drawn to the same way.
    @location(1) high: vec4<f32>,
}

@fragment
fn shadow_fragment(in: Stood) -> Shaded {
    if (picture(in.rect, in.of_, in.local).a < 0.7) {
        discard;
    }
    var out: Shaded;
    out.color = vec4<f32>(vec3<f32>(0.0018, 0.0004, 0.0094) * in.foot, in.foot);
    out.high = vec4<f32>(0.0);
    return out;
}

// ---- The dark ----------------------------------------------------------------

@group(1) @binding(0) var high: texture_2d<f32>;
@group(1) @binding(1) var lights: texture_2d<f32>;

@vertex
fn dark_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn near_at(corner: vec2<i32>) -> f32 {
    let size = vec2<i32>(view.lights.zw);
    return textureLoad(lights, clamp(corner, vec2<i32>(0), size - 1), 0).r;
}

// As the other view's (D-592): in steps, each run into the next by a pattern.
@fragment
fn dark_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let told = textureLoad(high, vec2<i32>(position.xy), 0);
    let night = pow(vec3<f32>(0.055, 0.03, 0.12), vec3<f32>(2.2));
    // Past the world's edge there is nothing but that.
    if (told.b == 0.0) {
        return vec4<f32>(pow(vec3<f32>(0.066, 0.04, 0.112), vec3<f32>(2.2)), 1.0);
    }
    let up = (told.r * 255.0 + told.g) / 255.0 * MOST;
    let pixel = floor(place_of(position.xy, up) * 32.0);
    let at = (pixel + 0.5) / 32.0 - view.lights.xy;
    let corner = vec2<i32>(floor(at));
    let on = at - floor(at);
    let near = mix(
        mix(near_at(corner), near_at(corner + vec2<i32>(1, 0)), on.x),
        mix(near_at(corner + vec2<i32>(0, 1)), near_at(corner + vec2<i32>(1, 1)), on.x),
        on.y,
    );
    let cell = vec2<u32>(vec2<i32>(pixel) & vec2<i32>(3));
    let even = cell & vec2<u32>(1u);
    let half_ = cell >> vec2<u32>(1u);
    let rank = f32(((even.x ^ even.y) * 2u + even.y) * 4u + (half_.x ^ half_.y) * 2u + half_.y);
    let steps = 14.0;
    let level = clamp(floor(near * steps + (rank + 0.5) / 16.0) / steps, 0.0, 1.0);
    let black = view.dark.x * (1.0 - smoothstep(0.0, 0.55, level));
    let warm = 0.11 * smoothstep(0.4, 1.0, level);
    return vec4<f32>(night * black + vec3<f32>(1.0, 0.42, 0.12) * warm, black);
}

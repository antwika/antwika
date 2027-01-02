// Sprites: tiles drawn anywhere, not only on the grid (D-74), one quad
// an instance.
//
// Each pixel finds where it is in its tile the way the tilemap does, so
// a sprite on a whole tile draws exactly what the tilemap would. Zoomed
// out past two pixels a tile, it draws the tile's average color.

struct View {
    // Screen size in pixels, then the tile at the screen's center.
    screen_center: vec4<f32>,
    // Pixels per tile, atlas columns, tile size in pixels, unused.
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var colors: texture_2d<f32>;
// The pictures of creatures (D-559), sixteen cells of sixty-four pixels across.
@group(0) @binding(3) var figures: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) at: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) scale: f32,
}

// A sprite may be drawn smaller than a tile, `scale` of one (D-375).
@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) tile: u32,
    @location(2) scale: f32,
) -> Out {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u)) * scale;
    let screen = view.screen_center.xy;
    let pixel = (at + corner - view.screen_center.zw) * view.params.x + screen * 0.5;
    var out: Out;
    out.position = vec4<f32>(pixel.x / screen.x * 2.0 - 1.0, 1.0 - pixel.y / screen.y * 2.0, 0.0, 1.0);
    out.at = at;
    out.tile = tile;
    out.scale = scale;
    return out;
}

struct Cast {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) at: vec2<f32>,
    @location(1) @interpolate(flat) way: vec2<f32>,
    @location(2) @interpolate(flat) much: f32,
    @location(3) @interpolate(flat) tile: u32,
}

// How far to each side of its foot a picture goes, and up, in pixels of the art.
fn reach(tile: u32) -> vec2<f32> {
    return select(vec2<f32>(16.0, f32(tile >> 16u)), vec2<f32>(20.0, 40.0), (tile & 0x8000u) != 0u);
}

// How thick what stands is, each way from its middle, in pixels of the art.
const THICK: f32 = 5.0;

// The shadow of what stands at `at` (D-599), as solid, and not as the flat picture it
// is: at each height a slice of it, as wide as its picture is there and rounded, is
// moved `way` times as far over the floor.
@vertex
fn shadow_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) way: vec2<f32>,
    @location(2) much: f32,
    @location(3) tile: u32,
) -> Cast {
    let most = reach(tile);
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let far = way * most.y;
    let low = vec2<f32>(-most.x, -THICK) + min(far, vec2<f32>(0.0));
    let high = vec2<f32>(most.x, THICK) + max(far, vec2<f32>(0.0));
    let to = at + mix(low, high, corner) / 32.0;
    let screen = view.screen_center.xy;
    let pixel = (to - view.screen_center.zw) * view.params.x + screen * 0.5;
    var out: Cast;
    out.position = vec4<f32>(pixel.x / screen.x * 2.0 - 1.0, 1.0 - pixel.y / screen.y * 2.0, 0.0, 1.0);
    out.at = at;
    out.way = way;
    out.much = much;
    out.tile = tile;
    return out;
}

// Whether the picture of `tile` is solid so many pixels right of its foot and up.
fn solid(tile: u32, aside: f32, up: f32) -> bool {
    let off = vec2<i32>(floor(vec2<f32>(aside, -up)));
    if ((tile & 0x8000u) != 0u) {
        let cell = tile & 0x7fffu;
        let corner = vec2<i32>(vec2<u32>(cell % 32u, cell / 32u) * 64u);
        return textureLoad(figures, corner + off + vec2<i32>(32, 50), 0).a > 0.7;
    }
    let columns = u32(view.params.y);
    let index = tile & 0x7fffu;
    let corner = vec2<i32>(vec2<u32>(index % columns, index / columns) * 32u);
    let at = clamp(off + vec2<i32>(16, i32(tile >> 16u)), vec2<i32>(0), vec2<i32>(31));
    return textureLoad(atlas, corner + at, 0).a > 0.7;
}

@fragment
fn shadow_fragment(in: Cast) -> @location(0) vec4<f32> {
    let world = view.screen_center.zw + (in.position.xy - view.screen_center.xy * 0.5) / view.params.x;
    // In pixels of the art, counted from its foot.
    let off = (world - in.at) * 32.0;
    let most = reach(in.tile);
    // The lowest of it that is between here and the light; told of at the end, as the
    // compiler of Windows would have a value on every way out.
    var much = 0.0;
    for (var up = 1.0; up < most.y; up += 2.0) {
        let from_ = off - in.way * up;
        let round_ = from_.x / most.x;
        let thick = THICK * sqrt(max(0.0, 1.0 - round_ * round_));
        if (abs(from_.y) <= thick && abs(from_.x) < most.x && solid(in.tile, from_.x, up)) {
            // Lighter, the farther from its foot, in steps.
            much = in.much * (1.0 - 0.75 * floor(up / most.y * 5.0) / 5.0);
            break;
        }
    }
    return vec4<f32>(vec3<f32>(0.0018, 0.0004, 0.0094) * much, much);
}

// A pixel of a picture, of a creature's or of the atlas, for `smoothed`.
fn art(cell: vec4<i32>, at: vec2<i32>) -> vec4<f32> {
    if (cell.w != 0) {
        return textureLoad(figures, cell.xy + at, 0);
    }
    return textureLoad(atlas, cell.xy + at, 0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let screen = view.screen_center.xy;
    let zoom = view.params.x;
    if ((in.tile & 0x8000u) != 0u) {
        let cell = in.tile & 0x7fffu;
        let corner = vec2<i32>(vec2<u32>(cell % 32u, cell / 32u) * 64u);
        let from_ = view.screen_center.zw + (in.position.xy - screen * 0.5) / zoom;
        let within = clamp((from_ - in.at) / in.scale, vec2<f32>(0.0), vec2<f32>(1.0));
        let at = clamp(within * 64.0, vec2<f32>(0.0), vec2<f32>(63.999));
        // Far off, one colour, its body's, on its own tile alone.
        if (zoom < 2.0) {
            if (any(at < vec2<f32>(16.0, 22.0)) || any(at >= vec2<f32>(48.0, 54.0))) {
                discard;
            }
            let color = textureLoad(figures, corner + vec2<i32>(32, 40), 0);
            return vec4<f32>(color.rgb * color.a, color.a);
        }
        return smoothed(vec4<i32>(corner, 64, 1), at, 64.0 / zoom / in.scale);
    }
    if (zoom < 2.0) {
        return textureLoad(colors, vec2<i32>(i32(in.tile), 0), 0);
    }
    let world = view.screen_center.zw + (in.position.xy - screen * 0.5) / zoom;
    let inside = clamp((world - in.at) / in.scale, vec2<f32>(0.0), vec2<f32>(1.0));
    let size = view.params.z;
    let columns = u32(view.params.y);
    let origin = vec2<u32>(in.tile % columns, in.tile / columns) * u32(size);
    let at = clamp(inside * size, vec2<f32>(0.0), vec2<f32>(size - 0.001));
    return smoothed(vec4<i32>(vec2<i32>(origin), i32(size), 0), at, size / zoom / in.scale);
}

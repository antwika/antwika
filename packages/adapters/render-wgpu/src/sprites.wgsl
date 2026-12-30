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

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let screen = view.screen_center.xy;
    let zoom = view.params.x;
    if ((in.tile & 0x8000u) != 0u) {
        let cell = in.tile & 0x7fffu;
        let corner = vec2<i32>(vec2<u32>(cell % 16u, cell / 16u) * 64u);
        let from_ = view.screen_center.zw + (in.position.xy - screen * 0.5) / zoom;
        let within = clamp((from_ - in.at) / in.scale, vec2<f32>(0.0), vec2<f32>(1.0));
        var at = vec2<i32>(min(floor(within * 64.0), vec2<f32>(63.0)));
        // Far off, one colour, its body's, on its own tile alone.
        if (zoom < 2.0) {
            if (any(at < vec2<i32>(16, 22)) || any(at >= vec2<i32>(48, 54))) {
                discard;
            }
            at = vec2<i32>(32, 40);
        }
        let color = textureLoad(figures, corner + at, 0);
        return vec4<f32>(color.rgb * color.a, color.a);
    }
    if (zoom < 2.0) {
        return textureLoad(colors, vec2<i32>(i32(in.tile), 0), 0);
    }
    let world = view.screen_center.zw + (in.position.xy - screen * 0.5) / zoom;
    let inside = clamp((world - in.at) / in.scale, vec2<f32>(0.0), vec2<f32>(1.0));
    let size = view.params.z;
    let columns = u32(view.params.y);
    let origin = vec2<u32>(in.tile % columns, in.tile / columns) * u32(size);
    let pixel = vec2<i32>(origin) + vec2<i32>(min(floor(inside * size), vec2<f32>(size - 1.0)));
    let color = textureLoad(atlas, pixel, 0);
    return vec4<f32>(color.rgb * color.a, color.a);
}

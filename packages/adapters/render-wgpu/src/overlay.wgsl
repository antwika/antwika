// What is drawn over the world, in screen pixels (D-93): boxes, and the
// glyphs of a small font, one quad an instance.

struct View {
    // Screen size in pixels, then the font's cell size in its texture.
    screen: vec4<f32>,
    // The tileset atlas's columns and its tiles' size in pixels (D-427).
    atlas: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var font: texture_2d<f32>;
@group(0) @binding(2) var tiles: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) glyph: u32,
    @location(2) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) at: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) glyph: u32,
    @location(3) color: vec4<f32>,
) -> Out {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let pixel = at + corner * size;
    var out: Out;
    out.position = vec4<f32>(pixel.x / view.screen.x * 2.0 - 1.0, 1.0 - pixel.y / view.screen.y * 2.0, 0.0, 1.0);
    out.local = corner;
    out.glyph = glyph;
    out.color = color;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var alpha = in.color.a;
    // A tile of the tileset, as the sprites draw it (D-427).
    if (in.glyph != 0xffffffffu && (in.glyph & 0x80000000u) != 0u) {
        let tile = in.glyph & 0x7fffffffu;
        let size = view.atlas.y;
        let columns = u32(view.atlas.x);
        let origin = vec2<u32>(tile % columns, tile / columns) * u32(size);
        let inside = clamp(in.local, vec2<f32>(0.0), vec2<f32>(1.0));
        let pixel = vec2<i32>(origin) + vec2<i32>(min(floor(inside * size), vec2<f32>(size - 1.0)));
        let color = textureLoad(tiles, pixel, 0);
        return vec4<f32>(color.rgb * color.a, color.a);
    }
    if (in.glyph != 0xffffffffu) {
        let cell = view.screen.zw;
        let inside = min(floor(clamp(in.local, vec2<f32>(0.0), vec2<f32>(1.0)) * cell), cell - 1.0);
        let texel = vec2<i32>(i32(f32(in.glyph) * cell.x + inside.x), i32(inside.y));
        alpha = alpha * textureLoad(font, texel, 0).a;
    }
    // The color is sRGB; the target takes light.
    let rgb = pow(in.color.rgb, vec3<f32>(2.2));
    return vec4<f32>(rgb * alpha, alpha);
}

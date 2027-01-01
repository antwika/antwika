// What is drawn over the world, in screen pixels (D-93): boxes, and the
// glyphs of a small font, one quad an instance.

struct View {
    // Screen size in pixels, then the font's cell size in its texture.
    screen: vec4<f32>,
    // The tileset atlas's columns and its tiles' size in pixels (D-427); and the
    // way a cut runs, and how far over it must be, in pixels, to be seen (D-589).
    atlas: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var font: texture_2d<f32>;
@group(0) @binding(2) var tiles: texture_2d<f32>;
// The pictures of creatures (D-559), sixteen cells of sixty-four pixels across.
@group(0) @binding(3) var figures: texture_2d<f32>;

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
    // How much of a glyph's cell a pixel covers, in the font's pixels.
    let covers = max(fwidth(in.local) * view.screen.zw, vec2<f32>(0.0001));
    // Not what is on the other side of a cut.
    let over = dot(in.position.xy, vec2<f32>(-sin(view.atlas.z), cos(view.atlas.z)));
    if (over < view.atlas.w) {
        discard;
    }
    // The dark over a tile (D-592): how near a light each of its corners is, the
    // one it is darkest at, and how dark that is. In steps of a pixel of the art, a
    // few of them, each run into the next by a pattern.
    if (in.glyph != 0xffffffffu && (in.glyph & 0xc0000000u) == 0xc0000000u) {
        let dark = f32(in.glyph & 0xffu) / 255.0;
        let pixel = clamp(floor(in.local * 32.0), vec2<f32>(0.0), vec2<f32>(31.0));
        let at = (pixel + 0.5) / 32.0;
        let near = mix(mix(in.color.r, in.color.g, at.x), mix(in.color.b, in.color.a, at.x), at.y);
        let even = vec2<u32>(pixel) & vec2<u32>(1u);
        let half_ = (vec2<u32>(pixel) >> vec2<u32>(1u)) & vec2<u32>(1u);
        let rank = f32(((even.x ^ even.y) * 2u + even.y) * 4u + (half_.x ^ half_.y) * 2u + half_.y);
        let steps = 14.0;
        let level = clamp(floor(near * steps + (rank + 0.5) / 16.0) / steps, 0.0, 1.0);
        let black = dark * (1.0 - smoothstep(0.0, 0.55, level));
        let warm = 0.11 * smoothstep(0.4, 1.0, level);
        let night = pow(vec3<f32>(0.055, 0.03, 0.12), vec3<f32>(2.2));
        return vec4<f32>(night * black + vec3<f32>(1.0, 0.42, 0.12) * warm, black);
    }
    // A tile of the tileset, as the sprites draw it (D-427).
    if (in.glyph != 0xffffffffu && (in.glyph & 0x80000000u) != 0u) {
        let tile = in.glyph & 0x7fffffffu;
        if ((tile & 0x8000u) != 0u) {
            let cell = tile & 0x7fffu;
            let corner = vec2<i32>(vec2<u32>(cell % 16u, cell / 16u) * 64u);
            let within = clamp(in.local, vec2<f32>(0.0), vec2<f32>(1.0));
            let at = vec2<i32>(min(floor(within * 64.0), vec2<f32>(63.0)));
            let color = textureLoad(figures, corner + at, 0);
            return vec4<f32>(color.rgb * color.a, color.a);
        }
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
        // As much of the pixel as the glyph covers (D-473): at a whole
        // scale a font's pixel is so many whole ones, as sharp as they
        // are; at any other, its strokes are all as wide as each other.
        let low = in.local * cell - covers / 2.0;
        let high = low + covers;
        let first = vec2<i32>(max(floor(low), vec2<f32>(0.0)));
        let last = min(min(vec2<i32>(ceil(high)), vec2<i32>(cell)), first + vec2<i32>(8));
        var covered = 0.0;
        for (var y = first.y; y < last.y; y = y + 1) {
            for (var x = first.x; x < last.x; x = x + 1) {
                let from_ = max(low, vec2<f32>(f32(x), f32(y)));
                let to = min(high, vec2<f32>(f32(x + 1), f32(y + 1)));
                let share = max(to - from_, vec2<f32>(0.0));
                let texel = vec2<i32>(i32(in.glyph * u32(cell.x)) + x, y);
                covered = covered + share.x * share.y * textureLoad(font, texel, 0).a;
            }
        }
        alpha = alpha * clamp(covered / (covers.x * covers.y), 0.0, 1.0);
    }
    // The color is sRGB; the target takes light.
    let rgb = pow(in.color.rgb, vec3<f32>(2.2));
    return vec4<f32>(rgb * alpha, alpha);
}

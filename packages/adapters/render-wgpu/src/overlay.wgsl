// What is drawn over the world, in screen pixels (D-93): boxes, and the
// glyphs of a font, one quad an instance.

struct View {
    // Screen size in pixels, and nothing more.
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
    let across = fwidth(in.local);
    // Not what is on the other side of a cut.
    let over = dot(in.position.xy, vec2<f32>(-sin(view.atlas.z), cos(view.atlas.z)));
    if (over < view.atlas.w) {
        discard;
    }
    // The dark over a tile (D-592): how near a light each of its corners is, the
    // one it is darkest at, and how dark that is. In steps of a pixel of the art, a
    // few of them, each run into the next by a pattern.
    if (in.glyph != 0xffffffffu && (in.glyph & 0xc0000000u) == 0xc0000000u) {
        // The dark along the edges of a screen (D-611): none in the middle, and all
        // of it in the corners.
        if ((in.glyph & 0x100u) != 0u) {
            let off = (in.local - 0.5) * 2.0;
            let far = length(off * vec2<f32>(0.86, 0.94));
            let much = smoothstep(0.5, 1.2, far) * alpha;
            return vec4<f32>(pow(in.color.rgb, vec3<f32>(2.2)) * much, much);
        }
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
        // Its square of the font's texture, all of it or as much as a narrow one is
        // wide (D-605); and as much of the pixel as the glyph covers (D-473), from a
        // texel at the least, which smooths what is drawn larger than it was painted.
        let side = 56.0;
        let wide = (in.glyph & 0x20000000u) != 0u;
        let square = in.glyph & 0x1fffffffu;
        let cell = vec2<f32>(select(32.0, side, wide), side);
        let covers = max(across * cell, vec2<f32>(1.0));
        let corner = vec2<i32>(vec2<u32>(square % 36u, square / 36u) * 56u);
        let low = in.local * cell - covers / 2.0;
        let high = low + covers;
        let first = vec2<i32>(max(floor(low), vec2<f32>(0.0)));
        let last = min(min(vec2<i32>(ceil(high)), vec2<i32>(cell)), first + vec2<i32>(10));
        var covered = 0.0;
        for (var y = first.y; y < last.y; y = y + 1) {
            for (var x = first.x; x < last.x; x = x + 1) {
                let from_ = max(low, vec2<f32>(f32(x), f32(y)));
                let to = min(high, vec2<f32>(f32(x + 1), f32(y + 1)));
                let share = max(to - from_, vec2<f32>(0.0));
                covered = covered + share.x * share.y * textureLoad(font, corner + vec2<i32>(x, y), 0).r;
            }
        }
        alpha = alpha * clamp(covered / (covers.x * covers.y), 0.0, 1.0);
    }
    // The color is sRGB; the target takes light.
    let rgb = pow(in.color.rgb, vec3<f32>(2.2));
    return vec4<f32>(rgb * alpha, alpha);
}

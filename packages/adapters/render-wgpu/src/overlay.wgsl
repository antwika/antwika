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
    // The same as light, and the way a cut is over: alike all over a quad, so worked
    // out at its corners alone, as some quads are as large as the screen (D-718).
    @location(3) @interpolate(flat) light: vec3<f32>,
    @location(4) @interpolate(flat) over: vec2<f32>,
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
    out.light = pow(color.rgb, vec3<f32>(2.2));
    out.over = vec2<f32>(-sin(view.atlas.z), cos(view.atlas.z));
    return out;
}

// A pixel of a picture, of a creature's or of the atlas, for `smoothed`.
fn art(cell: vec4<i32>, at: vec2<i32>) -> vec4<f32> {
    if (cell.w != 0) {
        return textureLoad(figures, cell.xy + at, 0);
    }
    return textureLoad(tiles, cell.xy + at, 0);
}

// Whether `at` is in the first half of its step, one or none, its edge a pixel wide.
fn half_of(at: f32, step_: f32) -> f32 {
    return clamp((0.25 - abs(fract(at) - 0.5)) * step_ + 0.5, 0.0, 1.0);
}

// How much of a pattern there is `at` so many pixels from its corner (D-677): bands,
// boards of squares, upright and tilted, that go by aslant, dots, and bent bands. Which,
// how far it has gone and how large it is are in `word`.
fn pattern(word: u32, at: vec2<f32>) -> f32 {
    let kind = word & 7u;
    let gone = f32((word >> 11u) & 1023u) / 1024.0;
    let step_ = f32((word >> 21u) & 511u);
    var by = at / step_;
    if (kind == 2u) {
        by = vec2<f32>(0.9 * by.x + 0.436 * by.y, 0.9 * by.y - 0.436 * by.x);
    }
    var much = half_of(by.x - gone, step_);
    if (kind == 1u || kind == 2u) {
        let other = half_of(by.y - gone, step_);
        much = much + other - 2.0 * much * other;
    }
    if (kind == 3u) {
        // Every other row half a step aside, each dot as large as its place has it.
        let down = by.y * 1.6 - gone;
        let row = floor(down);
        let off = vec2<f32>(fract(by.x + 0.5 * gone + 0.5 * (row - 2.0 * floor(row / 2.0))) - 0.5, (fract(down) - 0.5) / 1.6);
        much = clamp((0.17 - length(off)) * step_ + 0.5, 0.0, 1.0);
    }
    if (kind == 4u) {
        much = half_of(by.y * 0.8 + abs(fract(by.x * 0.5) - 0.5) - gone, step_ * 0.8);
    }
    return much;
}

fn stirred(a: f32, b: f32) -> f32 {
    return fract(sin(a * 12.9898 + b * 78.233) * 43758.5453);
}

// How far aside the bolt `own` is, so far along it in knots: from one to the next
// straight, and between those a little aside again.
fn jagged(own: f32, along: f32) -> f32 {
    let one = floor(along);
    let two = floor(along * 3.0);
    let large = mix(stirred(own, one), stirred(own, one + 1.0), fract(along)) - 0.5;
    let small = mix(stirred(own + 0.37, two), stirred(own + 0.37, two + 1.0), fract(along * 3.0)) - 0.5;
    return large * 2.0 + small * 0.8;
}

// What ties two together, `at` so many pixels from the corner of its box of `size`
// (D-676), laid over what is there. In `color` its own, and how strong it is.
fn tied(word: u32, at: vec2<f32>, size: vec2<f32>, color: vec4<f32>) -> vec4<f32> {
    let room = f32((word >> 23u) & 127u);
    let unit = room / 8.0;
    let share = f32((word >> 15u) & 255u) / 255.0;
    let beat = f32(word & 255u);
    // From the one end to the other.
    var a = vec2<f32>(room);
    var b = size - room;
    if ((word & 0x2000u) != 0u) {
        a.y = size.y - room;
        b.y = room;
    }
    if ((word & 0x4000u) != 0u) {
        let first = a;
        a = b;
        b = first;
    }
    let long = max(length(b - a), 1.0);
    let way = (b - a) / long;
    let on = dot(at - a, way);
    let aside = dot(at - a, vec2<f32>(-way.y, way.x));
    let t = clamp(on / long, 0.0, 1.0);
    let past = max(-on, on - long * share);
    let ink = pow(color.rgb, vec3<f32>(2.2));
    let strong = color.a;
    var light = vec3<f32>(0.0);
    var solid = 0.0;
    if ((word & 0x1000u) != 0u) {
        // A bolt: it strikes, sinks and strikes again, elsewhere each time.
        let strike = floor(beat / 4.0);
        let quiver = jagged(beat, t * 9.0) * 0.5;
        let knots = clamp(long / (11.0 * unit), 3.0, 16.0);
        let ends = clamp(min(t, 1.0 - t) * knots, 0.0, 1.0);
        let bend = (jagged(strike, t * knots) * 3.0 + quiver) * unit * ends;
        let flash = step(0.84, stirred(strike, 5.0)) * step(beat - strike * 4.0, 0.5);
        let sunk = 1.0 - 0.17 * (beat - strike * 4.0);
        let bright = sunk * (0.72 + 0.28 * stirred(beat, 3.0)) * (0.55 + 0.45 * strong) + 0.5 * flash;
        let thick = (0.35 + 0.65 * strong) * unit * (1.0 + 0.5 * flash);
        // Steep as it is, it is as thin.
        var off = abs(aside - bend) * 0.75;
        // Two forks leave it, and come to nothing.
        for (var nth = 1.0; nth < 2.5; nth += 1.0) {
            let from_ = 0.12 + 0.55 * stirred(strike, nth * 11.0);
            let gone = (t - from_) * long / (26.0 * unit);
            if (gone > 0.0 && gone < 1.0) {
                let side = select(-1.0, 1.0, stirred(strike, nth * 17.0) > 0.5);
                let fork = bend + side * gone * 5.5 * unit + jagged(strike + nth, gone * 3.0) * unit * gone;
                off = min(off, abs(aside - fork) * 0.75 + gone * thick);
            }
        }
        off = length(vec2<f32>(off, max(past, 0.0)));
        let core = clamp(thick - off + 0.5, 0.0, 1.0);
        let edge = clamp(thick + 0.9 * unit - off + 0.5, 0.0, 1.0);
        let reach = 2.6 * unit * (1.0 + flash);
        // None of its shine at the sides of its box.
        let within = clamp((room - abs(aside)) / (3.0 * unit), 0.0, 1.0) * clamp((room - past) / (3.0 * unit), 0.0, 1.0);
        let shine = exp(-off / reach) * 0.42 * bright * within;
        light = mix(ink * (edge * 0.8 + shine), vec3<f32>(1.0, 0.86, 0.8), core) * min(bright + 0.25 * core, 1.0);
        solid = max(max(core, edge * 0.85), shine * 0.5) * min(bright + 0.2, 1.0);
    } else {
        // A cord of two strands laid about each other, that hangs and sways a little.
        let turn = beat / 256.0 * 6.28319;
        let hangs = 4.0 * t * (1.0 - t) * unit * (1.2 + 0.8 * sin(turn));
        let from_ = aside - hangs * select(-1.0, 1.0, way.x > 0.0);
        let thick = (0.6 + 0.75 * strong) * unit;
        let wound = on / (thick * 1.55);
        let swing = sin(wound) * thick * 0.72;
        let over = cos(wound);
        let first = clamp(thick - abs(from_ - swing) + 0.5, 0.0, 1.0);
        let second = clamp(thick - abs(from_ + swing) + 0.5, 0.0, 1.0);
        let lit_one = 0.62 + 0.3 * over - 0.3 * (from_ - swing) / thick;
        let lit_two = 0.62 - 0.3 * over - 0.3 * (from_ + swing) / thick;
        let before = over > 0.0;
        // The strand before, over the other; between them a line of shade.
        let front = select(second, first, before);
        let back = select(first, second, before);
        let lit = mix(select(lit_one, lit_two, before), select(lit_two, lit_one, before), front);
        // A light goes along it, to whom it is for.
        let pulse = abs(fract(on / (64.0 * unit) - beat / 128.0) - 0.5);
        let glow = exp(-pulse * pulse * 46.0) * (0.35 + 0.65 * strong);
        let cover = max(front, back) * clamp(0.5 - past, 0.0, 1.0);
        let rim = clamp(thick * 1.72 + 0.8 * unit - abs(from_) + 0.5, 0.0, 1.0) * clamp(0.5 - past, 0.0, 1.0);
        let within = clamp((room - abs(aside)) / (3.0 * unit), 0.0, 1.0) * clamp(1.0 - past / (2.0 * unit), 0.0, 1.0);
        let shine = exp(-abs(from_) / (2.2 * unit)) * (0.1 + 0.32 * glow) * within;
        let wool = ink * clamp(lit, 0.16, 1.0) * (0.62 + 0.75 * glow) + vec3<f32>(0.3, 0.2, 0.1) * glow * lit;
        light = mix(vec3<f32>(0.008, 0.004, 0.012) * rim, wool, cover) + ink * shine * (1.0 - cover);
        solid = max(max(cover, rim * 0.8), shine * 0.4);
    }
    return vec4<f32>(light, clamp(solid, 0.0, 1.0));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var alpha = in.color.a;
    let across = fwidth(in.local);
    // Not what is on the other side of a cut.
    let over = dot(in.position.xy, in.over);
    if (over < view.atlas.w) {
        discard;
    }
    // A plain box, as most of what is large is.
    if (in.glyph == 0xffffffffu) {
        return vec4<f32>(in.light * alpha, alpha);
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
            return vec4<f32>(in.light * much, much);
        }
        // A drop (D-639): round, its edge a little in and out, as it is drawn.
        if ((in.glyph & 0x200u) != 0u) {
            let off = (in.local - 0.5) * 2.0;
            let far = max(length(off), 0.001);
            let turn = atan2(off.y, off.x);
            let own = f32(in.glyph & 0xffu);
            let edge = 0.88 + 0.07 * sin(turn * 2.0 + own) + 0.05 * sin(turn * 5.0 + own * 2.3);
            let pixel = 2.0 * length(off * across) / far;
            let much = clamp((edge - far) / pixel + 0.5, 0.0, 1.0) * alpha;
            return vec4<f32>(in.light * much, much);
        }
        // A pattern behind a picture (D-677).
        if ((in.glyph & 0x400u) != 0u) {
            let much = pattern(in.glyph, in.local / across) * alpha;
            return vec4<f32>(in.light * much, much);
        }
        // What ties two together (D-676).
        if ((in.glyph & 0x800u) != 0u) {
            return tied(in.glyph, in.local / across, vec2<f32>(1.0) / across, in.color);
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
            let corner = vec2<i32>(vec2<u32>(cell % 32u, cell / 32u) * 64u);
            let within = clamp(in.local, vec2<f32>(0.0), vec2<f32>(1.0));
            let at = clamp(within * 64.0, vec2<f32>(0.0), vec2<f32>(63.999));
            return smoothed(vec4<i32>(corner, 64, 1), at, 64.0 * across.x);
        }
        let size = view.atlas.y;
        let columns = u32(view.atlas.x);
        let origin = vec2<u32>(tile % columns, tile / columns) * u32(size);
        let inside = clamp(in.local, vec2<f32>(0.0), vec2<f32>(1.0));
        let at = clamp(inside * size, vec2<f32>(0.0), vec2<f32>(size - 0.001));
        return smoothed(vec4<i32>(vec2<i32>(origin), i32(size), 0), at, size * across.x);
    }
    if (in.glyph != 0xffffffffu) {
        // Its square of the font's texture, all of it or as much as a narrow one is
        // wide (D-605); and as much of the pixel as the glyph covers (D-473), from a
        // texel at the least, which smooths what is drawn larger than it was painted.
        // Those written large are painted large, under the others (D-678).
        let wide = (in.glyph & 0x20000000u) != 0u;
        let large = (in.glyph & 0x10000000u) != 0u;
        let square = in.glyph & 0x0fffffffu;
        let side = select(56u, 168u, large);
        let many = select(36u, 12u, large);
        let cell = vec2<f32>(f32(side) * select(0.5714286, 1.0, wide), f32(side));
        let covers = max(across * cell, vec2<f32>(1.0));
        let corner = vec2<i32>(vec2<u32>(square % many, square / many) * side + vec2<u32>(0u, select(0u, 1008u, large)));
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
        // Drawn larger than it was painted, how much of a texel is covered says how far
        // off the edge is: it is drawn there, a pixel of the screen wide (D-678).
        let sharp = max(1.0 / max(across.y * cell.y, 0.0001), 1.0);
        let share = covered / (covers.x * covers.y);
        alpha = alpha * clamp((share - 0.5) * sharp + 0.5, 0.0, 1.0);
    }
    // The color is sRGB; the target takes light.
    let rgb = in.light;
    return vec4<f32>(rgb * alpha, alpha);
}

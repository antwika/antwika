// The stairs of the pixel art, rounded (D-637): where the edge between two colours runs
// aslant over the pixels, their corners are cut along it, as xBR does, so that a slope
// is a slope and a corner is a little round. Nothing is blurred: inside a colour, along
// a straight edge and at a pixel that stands alone, such as an eye, all is as it was
// painted. What is before and after this in the shader says how a pixel is read, by
// `art`: where its picture is in `of`, and which of its pixels.

// How much of a cut corner is cut: none as it was painted, and one all of it.
const SMOOTH: f32 = 1.0;
// How unlike two colours may be and count as one.
const ALIKE: f32 = 0.07;

// A pixel of the picture as it is seen, by which colours are told apart; one past the
// edge of its picture is as the last before it, so that nothing is taken from the
// picture beside it, and pictures side by side meet.
fn seen(cell: vec4<i32>, at: vec2<i32>) -> vec4<f32> {
    let color = art(cell, clamp(at, vec2<i32>(0), vec2<i32>(cell.z - 1)));
    return vec4<f32>(sqrt(color.rgb * color.a), color.a);
}

fn unlike(a: vec4<f32>, b: vec4<f32>) -> f32 {
    return dot(abs(a - b), vec4<f32>(0.35, 0.5, 0.25, 0.6));
}

fn alike(a: vec4<f32>, b: vec4<f32>) -> bool {
    return unlike(a, b) < ALIKE;
}

// The light of what `seen` told of.
fn light_of(color: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(color.rgb * color.rgb, color.a);
}

// What is cut off a corner of a pixel: how much, and what is there instead.
struct Cut {
    color: vec4<f32>,
    much: f32,
}

// What of the pixel `at`, which is `e`, is cut off at its corner towards `to`, between
// `f` and `h` beside it. `inside` is where in the pixel it is asked, one and one that
// corner, and `wide` a pixel of the screen. The letters are those xBR is told of with,
// here for the corner low and right:
//
//   .  b  c
//   d  e  f  f4
//   g  h  i  i4
//      h5 i5
fn cut(cell: vec4<i32>, at: vec2<i32>, to: vec2<i32>, inside: vec2<f32>, wide: f32, e: vec4<f32>, f: vec4<f32>, h: vec4<f32>) -> Cut {
    var out = Cut(e, 0.0);
    let x = vec2<i32>(to.x, 0);
    let y = vec2<i32>(0, to.y);
    if (!alike(e, f) && !alike(e, h)) {
        let b = seen(cell, at - y);
        let d = seen(cell, at - x);
        let c = seen(cell, at + x - y);
        let g = seen(cell, at - x + y);
        let i = seen(cell, at + to);
        let f4 = seen(cell, at + 2 * x);
        let h5 = seen(cell, at + 2 * y);
        // What is cut is of something larger behind it, or of a line aslant with nothing
        // beside it: one that stands alone is left as it is, and so is a pattern of
        // every other, which would be a trellis. So is what a thin line parts from more
        // of its own, if it is but a point.
        let larger = alike(e, b) || alike(e, d);
        let line = (alike(e, c) || alike(e, g)) && !alike(e, i) && !alike(e, f4) && !alike(e, h5);
        let parted = alike(e, i) && !(alike(e, b) && alike(e, d));
        if ((larger || line) && !parted) {
            let i4 = seen(cell, at + to + x);
            let i5 = seen(cell, at + to + y);
            // Whether the edge runs by this corner, and not across it.
            let along = unlike(e, c) + unlike(e, g) + unlike(i, h5) + unlike(i, f4) + 4.0 * unlike(h, f);
            let across = unlike(h, d) + unlike(h, i5) + unlike(f, i4) + unlike(f, b) + 4.0 * unlike(e, i);
            let open = (!alike(f, b) && !alike(f, c)) || (!alike(h, d) && !alike(h, g))
                || (alike(e, i) && ((!alike(f, f4) && !alike(f, i4)) || (!alike(h, h5) && !alike(h, i5))))
                || alike(e, g) || alike(e, c);
            if (along < across && open) {
                // Aslant; or two along for each one over, flatter or steeper.
                var far = (inside.x + inside.y - 1.5) * 0.7071;
                if (2.0 * unlike(f, g) <= unlike(h, c) && !alike(e, g) && !alike(d, g)) {
                    far = max(far, (inside.y + 0.5 * inside.x - 1.0) * 0.8944);
                }
                if (unlike(f, g) >= 2.0 * unlike(h, c) && !alike(e, c) && !alike(b, c)) {
                    far = max(far, (inside.x + 0.5 * inside.y - 1.0) * 0.8944);
                }
                out.much = clamp(far / wide + 0.5, 0.0, 1.0);
                out.color = select(h, f, unlike(e, f) <= unlike(e, h));
            }
        }
    }
    return out;
}

// The light of a pixel of the picture, its own times how solid it is.
fn plain(cell: vec4<i32>, at: vec2<i32>) -> vec4<f32> {
    let color = art(cell, clamp(at, vec2<i32>(0), vec2<i32>(cell.z - 1)));
    return vec4<f32>(color.rgb * color.a, color.a);
}

// The same as `smoothed` from so far off that no corner is cut: the pixels about it
// alone, as light, which is all there is to see of them, at a part of the work (D-718).
fn far_off(cell: vec4<i32>, at: vec2<f32>, wide: f32) -> vec4<f32> {
    let pixel = vec2<i32>(floor(at));
    let off = fract(at) - 0.5;
    let to = vec2<i32>(select(vec2<f32>(-1.0), vec2<f32>(1.0), off >= vec2<f32>(0.0)));
    let over = max(0.5 - (0.5 - abs(off)) / wide, vec2<f32>(0.0));
    let near = mix(plain(cell, pixel), plain(cell, pixel + vec2<i32>(to.x, 0)), over.x);
    let next = mix(plain(cell, pixel + vec2<i32>(0, to.y)), plain(cell, pixel + to), over.x);
    return mix(near, next, over.y);
}

// The colour at `at`, in pixels of the picture `cell` (its corner in its texture, its
// side, and what else `art` is to know), `wide` of them to a pixel of the screen: as it
// is laid over what is there, its light times how solid it is.
fn smoothed(cell: vec4<i32>, at: vec2<f32>, wide: f32) -> vec4<f32> {
    if (wide >= 1.5) {
        return far_off(cell, at, wide);
    }
    let pixel = vec2<i32>(floor(at));
    let e = seen(cell, pixel);
    let off = fract(at) - 0.5;
    let aside = abs(off);
    // Picked as fractions: a browser's shaders pick no whole numbers side by side.
    let to = vec2<i32>(select(vec2<f32>(-1.0), vec2<f32>(1.0), off >= vec2<f32>(0.0)));
    // A pixel of the screen that lies across an edge of one of the art is of both, or
    // edges would leap by a whole one as the view moves.
    let over = max(0.5 - (0.5 - aside) / wide, vec2<f32>(0.0));
    // No cut comes as near to its middle as this, and none is seen from far off.
    let cuts = SMOOTH * clamp(3.0 - 2.0 * wide, 0.0, 1.0);
    let by = max(aside.x, aside.y) > 0.166 - 0.56 * wide && cuts > 0.0;
    var light = light_of(e);
    if (by || over.x > 0.0 || over.y > 0.0) {
        let f = seen(cell, pixel + vec2<i32>(to.x, 0));
        let h = seen(cell, pixel + vec2<i32>(0, to.y));
        // The corner it is by, and the next along the nearest edge, whose cut may be
        // flat enough to come here; neither is cut, as most are not, if it is like what
        // is over that edge.
        let level = aside.y > aside.x;
        if (by && !alike(e, select(f, h, level))) {
            var other = cut(cell, pixel, to, 0.5 + aside, wide, e, f, h);
            let turned = select(vec2<i32>(1, -1), vec2<i32>(-1, 1), level);
            let next = to * turned;
            let beside = seen(cell, pixel + select(vec2<i32>(0, next.y), vec2<i32>(next.x, 0), level));
            let second = cut(cell, pixel, next, 0.5 + aside * vec2<f32>(turned), wide, e,
                select(f, beside, level), select(beside, h, level));
            if (second.much > other.much) {
                other = second;
            }
            // Mixed as light is, and not as it is seen.
            light = mix(light, light_of(other.color), other.much * cuts);
        }
        var far = f;
        if (over.x > 0.0 && over.y > 0.0) {
            far = seen(cell, pixel + to);
        }
        light = mix(mix(light, light_of(f), over.x), mix(light_of(h), light_of(far), over.x), over.y);
    }
    return light;
}

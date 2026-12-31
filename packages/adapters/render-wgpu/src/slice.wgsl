// A finished frame cut in two (D-589): each half slid along the cut and a little
// apart, white between them, and over each a field of its own colour that comes in
// from its side.

struct View {
    // The screen in pixels, the way the cut runs, and for how long it has been.
    screen: vec4<f32>,
    // How far each half is slid, half the white between them, how far the fields
    // are in, and how white it all is.
    moved: vec4<f32>,
    // How far along the blade is that cuts it, and how wide it is.
    blade: vec4<f32>,
    // The fields' colours, by the cut and at the edge: of the one half, and of the
    // other.
    near_one: vec4<f32>,
    far_one: vec4<f32>,
    near_two: vec4<f32>,
    far_two: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var frame: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn light(color: vec3<f32>) -> vec3<f32> {
    return pow(color, vec3<f32>(2.2));
}

fn drawn(at: f32) -> f32 {
    return fract(sin(at * 127.1) * 43758.547);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = view.screen.xy;
    let along = vec2<f32>(cos(view.screen.z), sin(view.screen.z));
    let over = vec2<f32>(-along.y, along.x);
    let from_middle = position.xy - size / 2.0;
    let off = dot(from_middle, over);
    let side = select(-1.0, 1.0, off >= 0.0);
    let gap = view.moved.y;
    // How far the farthest corner is from the cut.
    let reach = (abs(over.x) * size.x + abs(over.y) * size.y) / 2.0;
    let source = position.xy - side * (over * gap + along * view.moved.x);
    var color = light(vec3<f32>(0.10, 0.063, 0.125));
    if (all(source >= vec2<f32>(0.0)) && all(source < size)) {
        color = textureLoad(frame, vec2<i32>(source), 0).rgb;
    }
    let far = abs(off) - gap;
    if (view.moved.z > 0.0 && far >= (1.0 - view.moved.z) * reach) {
        let share = clamp(far / reach, 0.0, 1.0);
        let one = mix(view.near_one.rgb, view.far_one.rgb, share);
        let two = mix(view.near_two.rgb, view.far_two.rgb, share);
        color = light(select(one, two, side > 0.0));
        // Lines that rush by along the cut, each half its own way.
        let step = size.y / 34.0;
        let row = floor(far / step);
        let own = drawn(row + side * 40.0);
        let run = dot(from_middle, along) * side / size.y + view.screen.w * (1.2 + own) + own * 7.0;
        let long = 0.12 + 0.2 * drawn(row + 9.0);
        let thin = abs(fract(far / step) - 0.5) < 0.06 + 0.1 * drawn(row + 3.0);
        if (thin && fract(run / 1.7) * 1.7 < long) {
            color = mix(color, vec3<f32>(1.0), 0.16 + 0.2 * own);
        }
    }
    // The white between the halves, its edges smooth.
    color = mix(color, vec3<f32>(1.0), clamp(gap - abs(off) + 0.5, 0.0, 1.0) * step(0.01, gap));
    // The blade: from the foot up, thickest in the middle.
    if (view.blade.x > 0.0 && view.blade.y > 0.0) {
        let half = length(size) * 0.62;
        let tip = 2.0 * half * view.blade.x;
        let at = (dot(from_middle, along) + half) / tip;
        let thick = view.blade.y * (1.0 - abs(at * 2.0 - 1.0));
        if (at > 0.0 && at < 1.0) {
            color = mix(color, vec3<f32>(1.0), clamp(thick - abs(off) + 0.5, 0.0, 1.0));
        }
    }
    color = mix(color, vec3<f32>(1.0), view.moved.w);
    return vec4<f32>(color, 1.0);
}

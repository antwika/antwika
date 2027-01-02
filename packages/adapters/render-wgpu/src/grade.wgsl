// A finished frame as bright and with as much contrast as whoever looks at it asked
// for (D-625), and, a very little, as on a tube of glass (D-679).

struct View {
    // How bright, how much contrast, how much of a tube, and how many pixels from one
    // of its lines to the next.
    much: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var frame: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    var light = textureLoad(frame, at, 0).rgb;
    var shade = 1.0;
    let tube = view.much.z;
    if (tube > 0.0) {
        let size = vec2<f32>(textureDimensions(frame));
        let off = position.xy / size * 2.0 - 1.0;
        // Red and blue part by less than a pixel, and by the sides alone.
        let apart = off.x * off.x * off.x * 0.6 * tube;
        let side = select(-1, 1, apart > 0.0);
        let last = i32(size.x) - 1;
        let red = textureLoad(frame, vec2<i32>(clamp(at.x - side, 0, last), at.y), 0).r;
        let blue = textureLoad(frame, vec2<i32>(clamp(at.x + side, 0, last), at.y), 0).b;
        light.r = mix(light.r, red, abs(apart));
        light.b = mix(light.b, blue, abs(apart));
        // A line is a whole number of pixels, so that none beats against another; as
        // light over all of them as without.
        let line_ = cos(floor(position.y) / view.much.w * 6.28319);
        let corner = dot(off, off) * 0.5;
        shade = (1.0 + 0.05 * line_ * tube) * (1.0 - 0.2 * corner * corner * tube);
    }
    light = light * shade;
    if (view.much.x != 1.0 || view.much.y != 1.0) {
        // As the eye has it, and not as light adds up: about the middle grey.
        let seen = pow(light, vec3<f32>(1.0 / 2.2));
        let toned = ((seen - 0.5) * view.much.y + 0.5) * view.much.x;
        light = pow(clamp(toned, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
    }
    return vec4<f32>(light, 1.0);
}

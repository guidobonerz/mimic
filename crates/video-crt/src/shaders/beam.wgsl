// Vector display, GPU path (src/beam.rs has the model): the beam's
// segments drawn as light on the phosphor, at the size of the window's
// picture rectangle.
//
// Three passes per frame:
// 1. `fs_carry`: the excitation left from the last frame (`glow_prev`)
//    gives its share of light in this frame and keeps the rest.
// 2. `vs_line`/`fs_line`: every segment as a quad around it, added
//    (blending one + one) into the light and the excitation. The beam's
//    spot is a Gaussian of `sigma`; a segment of length L and energy E
//    puts E/L along its path, convolved with the spot. Across: the
//    Gaussian; along: the difference of two normal CDFs, so segments that
//    join leave neither a gap nor a bright knot, and a point the beam rests
//    on (L near 0) is the spot itself.
// 3. `fs_resolve`: the phosphor's saturating curve 1 - e^(-E/scale), then
//    the overlay in front of the screen (overlay.rs's filter: alpha the
//    coverage, colour what passes, plus the room's light on the sheet).
//
// Coordinates are the machine picture's pixels (`ref_size`), y downwards;
// energies are per pixel of that picture, so the look does not depend on
// the window's size.

struct Params {
    // The machine picture's size: the segments' coordinate space.
    ref_size: vec2<f32>,
    // The render target's size in pixels.
    target_size: vec2<f32>,
    // The spot's standard deviation in picture pixels.
    sigma: f32,
    // Energy per pixel at which the phosphor reaches 1 - 1/e.
    scale: f32,
    // Carry pass: the share of the old excitation given off as light in
    // this frame, and the share kept for the next one.
    carry_light: f32,
    carry_keep: f32,
    // The room's light on the overlay sheet.
    ambient: f32,
    // 1: an overlay is bound and drawn.
    overlay_on: f32,
    pad0: f32,
    pad1: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
// Carry pass: the excitation at the end of the last frame.
@group(1) @binding(0) var glow_prev: texture_2d<f32>;
// Resolve pass: the frame's light, the overlay and its sampler.
@group(1) @binding(1) var light: texture_2d<f32>;
@group(1) @binding(2) var overlay: texture_2d<f32>;
@group(1) @binding(3) var overlay_sampler: sampler;

struct Mrt {
    @location(0) light: vec4<f32>,
    @location(1) glow: vec4<f32>,
};

const INV_SQRT_2PI: f32 = 0.3989422804;

// The error function (Abramowitz and Stegun 7.1.26, error below 1.5e-7).
fn erf(x: f32) -> f32 {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t;
    let y = 1.0 - poly * exp(-a * a);
    return select(-y, y, x >= 0.0);
}

// The standard normal distribution's CDF.
fn phi(x: f32) -> f32 {
    return 0.5 * (1.0 + erf(x * 0.7071067812));
}

struct FullOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> FullOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: FullOut;
    out.position = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

@fragment
fn fs_carry(in: FullOut) -> Mrt {
    let g = textureLoad(glow_prev, vec2<i32>(floor(in.position.xy)), 0).rgb;
    var out: Mrt;
    out.light = vec4<f32>(g * params.carry_light, 0.0);
    out.glow = vec4<f32>(g * params.carry_keep, 0.0);
    return out;
}

struct LineOut {
    @builtin(position) position: vec4<f32>,
    // Along the segment from its start, and across it, in picture pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) len: f32,
    @location(2) @interpolate(flat) light: vec3<f32>,
    @location(3) @interpolate(flat) glow: vec3<f32>,
};

@vertex
fn vs_line(
    @builtin(vertex_index) vi: u32,
    @location(0) ends: vec4<f32>,
    @location(1) light_e: vec4<f32>,
    @location(2) glow_e: vec4<f32>,
) -> LineOut {
    let a = ends.xy;
    let d = ends.zw - a;
    let len = length(d);
    var dir = vec2<f32>(1.0, 0.0);
    if (len > 1e-4) {
        dir = d / len;
    }
    let nrm = vec2<f32>(-dir.y, dir.x);
    // The spot's reach: beyond 4 sigma it adds nothing visible.
    let r = 4.0 * params.sigma;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    );
    let c = corners[vi % 6u];
    let along = select(-r, len + r, c.x > 0.5);
    let across = c.y * r;
    let p = a + dir * along + nrm * across;
    var out: LineOut;
    out.position = vec4<f32>(
        p.x / params.ref_size.x * 2.0 - 1.0,
        1.0 - p.y / params.ref_size.y * 2.0,
        0.0,
        1.0,
    );
    out.local = vec2<f32>(along, across);
    out.len = len;
    out.light = light_e.rgb;
    out.glow = glow_e.rgb;
    return out;
}

@fragment
fn fs_line(in: LineOut) -> Mrt {
    let s = params.sigma;
    let u = in.local.x;
    let v = in.local.y;
    let across = exp(-0.5 * v * v / (s * s)) * INV_SQRT_2PI / s;
    var along: f32;
    if (in.len < 0.25) {
        // A point (or nearly): the spot itself, centred on the segment.
        let w = u - 0.5 * in.len;
        along = exp(-0.5 * w * w / (s * s)) * INV_SQRT_2PI / s;
    } else {
        along = (phi((in.len - u) / s) - phi(-u / s)) / in.len;
    }
    let k = across * max(along, 0.0);
    var out: Mrt;
    out.light = vec4<f32>(in.light * k, 0.0);
    out.glow = vec4<f32>(in.glow * k, 0.0);
    return out;
}

@fragment
fn fs_resolve(in: FullOut) -> @location(0) vec4<f32> {
    let e = max(textureLoad(light, vec2<i32>(floor(in.position.xy)), 0).rgb, vec3<f32>(0.0));
    var c = vec3<f32>(1.0) - exp(-e / max(params.scale, 1e-6));
    if (params.overlay_on > 0.5) {
        let uv = in.position.xy / params.target_size;
        let o = textureSampleLevel(overlay, overlay_sampler, uv, 0.0);
        c = c * (1.0 - o.a) + (c * o.rgb + params.ambient * o.rgb) * o.a;
    }
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

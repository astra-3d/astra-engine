// Shafts of light, as exact sums and without steps along the pixels. Needs `layers.wgsl`.
//
// Light of the sun goes the same way everywhere. So one can push every place in the water back
// up along it, to where it came through the surface. Then a straight look into the water is a
// straight line on the picture of the light, and all of these lines begin at one point: where
// the light came in that is at the eye. `gather` adds up the picture along lines from there.
// `fill` makes a table from it, for all directions and distances: around the way of the sun,
// away from it, and along the look. A pixel reads the table once.

struct Fan {
    // The way to the sun in the water.
    sun: vec3f,
    // How deep the eye is under the water at rest.
    depth: f32,
    // Two ways across it.
    first: vec3f,
    strength: f32,
    second: vec3f,
    padding: f32,
    // What a metre takes of what one sees, and a metre of depth of the sun.
    takes: vec3f,
    corner_x: f32,
    beam: vec3f,
    corner_y: f32,
    // The middle of the picture, and the ways to its edges, all divided by their squares.
    ahead: vec3f,
    more: f32,
    right: vec3f,
    more_right: f32,
    down: vec3f,
    more_down: f32,
}

// As in `under.rs`, `under.wgsl` and `shafts.rs`.
const ANGLES = 1536u;
const TILTS = 48u;
const SLICES = 24u;
const RINGS = 256u;
// How far the table goes, and how far on the surface.
const FAR = 40.0;
const WIDE = 40.0;
const TURN = 6.28318531;

@group(0) @binding(0) var<uniform> fan: Fan;
@group(0) @binding(1) var pattern: texture_2d<f32>;
@group(0) @binding(2) var pattern_sampler: sampler;
@group(0) @binding(3) var<storage, read_write> sums: array<vec4f>;
@group(0) @binding(4) var table: texture_storage_3d<rgba16float, write>;

// Where a direction goes on the surface, per metre.
fn on_surface(way: vec3f) -> vec2f {
    return way.xz - fan.sun.xz * (way.y / fan.sun.y);
}

fn across_sun(angle: u32) -> vec3f {
    let turn = f32(angle) / f32(ANGLES) * TURN;
    return fan.first * cos(turn) + fan.second * sin(turn);
}

fn ring(i: f32) -> f32 {
    let part = i / f32(RINGS);
    return WIDE * part * part;
}

@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let angle = id.x;
    let line = normalize(on_surface(across_sun(angle)));
    let eye = vec2f(fan.corner_x, fan.corner_y) + fan.sun.xz / fan.sun.y * fan.depth;
    let texels = f32(textureDimensions(pattern).x) / 32.0;
    var sum = vec4f(0.0);
    let row = angle * (RINGS + 1u);
    sums[row] = sum;
    for (var i = 0u; i < RINGS; i++) {
        let from_here = ring(f32(i));
        let to_there = ring(f32(i + 1u));
        let long = to_there - from_here;
        var found = vec4f(0.0);
        for (var j = 0; j < 2; j++) {
            let far = from_here + long * (0.25 + 0.5 * f32(j));
            let wide = max(long * 0.5, far * TURN / f32(ANGLES)) * texels;
            let at = (eye + line * far) / 32.0;
            // The sun is not a point and water blurs, so what is deep is softer.
            let sharp = textureSampleLevel(pattern, pattern_sampler, at, log2(max(wide, 4.0)));
            let soft = textureSampleLevel(pattern, pattern_sampler, at, log2(max(wide, 8.0)));
            found += 0.5 * vec4f(sharp.xyz, soft.w);
        }
        sum += (found - 1.0) * long;
        sums[row + i + 1u] = sum;
    }
}

// The sum up to a distance on the surface.
fn sum_to(row: u32, far: f32) -> vec4f {
    let place = min(sqrt(far / WIDE), 1.0) * f32(RINGS);
    let i = min(u32(place), RINGS - 1u);
    let from_here = ring(f32(i));
    let part = saturate((far - from_here) / (ring(f32(i + 1u)) - from_here));
    return mix(sums[row + i], sums[row + i + 1u], part);
}

// How far a direction is from the way of the sun. There are more of them close to it and close
// to the way away from it, where shafts meet. `under.wgsl` has the inverse.
fn tilt(i: u32) -> f32 {
    let part = f32(i) / f32(TILTS - 1u);
    return 0.5 * TURN * part * part * (3.0 - 2.0 * part);
}

@compute @workgroup_size(8, 8)
fn fill(@builtin(global_invocation_id) id: vec3u) {
    let turned = tilt(id.y);
    let aside = across_sun(id.x);
    let way = fan.sun * cos(turned) + aside * sin(turned);
    // Only what is in the picture, and a little around it.
    let ahead = dot(way, fan.ahead);
    if ahead < -0.12 || abs(dot(way, fan.right)) > max(ahead, 0.0) + fan.more_right
        || abs(dot(way, fan.down)) > max(ahead, 0.0) + fan.more_down {
        return;
    }
    let speed = length(on_surface(aside)) * sin(turned);
    let row = id.x * (RINGS + 1u);
    let rate = fan.takes - fan.beam * way.y;
    var light = vec3f(0.0);
    var before = 0.0;
    var sum = vec4f(0.0);
    for (var k = 0u; k < SLICES; k++) {
        let part = f32(k + 1u) / f32(SLICES);
        let far = FAR * part * part;
        let middle = 0.5 * (before + far);
        let depth = fan.depth - way.y * middle;
        // Close to the way of the sun, a look stays in the same light for long.
        let from_here = speed * before;
        let to_there = max(speed * far, from_here + 0.02);
        let next = sum_to(row, to_there);
        let start = select(sum, sum_to(row, from_here), speed * far < from_here + 0.02);
        let mean = (next - start) / (to_there - from_here);
        sum = next;
        if depth > 0.0 && to_there < WIDE {
            let bright = max(layered(mean + 1.0, depth) * fan.strength, -1.0);
            light += bright * (far - before) * exp(-max(rate * middle, vec3f(-8.0)) - fan.beam * fan.depth);
        }
        before = far;
        textureStore(table, vec3u(id.x, id.y, k), vec4f(light, 0.0));
    }
}

// The sand on the bed of the sea: waves have left ripples in it. A formula of the place, so it is
// the same for all. Needs `common.wgsl`.

@group(2) @binding(4) var<storage, read> bottom: Bottom;
@group(2) @binding(5) var bed: texture_2d_array<u32>;

// The bed of the sea around the camera. `bottom.rs` has the same layout.
struct Bottom {
    first: vec2i,
    raise: f32,
    padding: f32,
    outside: vec4u,
    layers: array<u32, 81>,
}

// The height of the bed at a place, both relative to the camera. `points.wgsl` reads the same.
fn bed_at(place: vec2f) -> f32 {
    let at = place + water.corner + 512.0;
    let sector = floor(at / 1024.0);
    let cell = vec2i(sector) - bottom.first;
    var found = f32(bottom.outside.x);
    if all(cell >= vec2i(0)) && all(cell < vec2i(9)) {
        let layer = bottom.layers[cell.y * 9 + cell.x];
        if layer > 0u {
            let inside = (at - sector * 1024.0) / 8.0;
            let quad = min(floor(inside), vec2f(127.0));
            let part = inside - quad;
            let first = vec2i(quad);
            let a = f32(textureLoad(bed, first, layer - 1u, 0).x);
            let b = f32(textureLoad(bed, first + vec2i(1, 0), layer - 1u, 0).x);
            let c = f32(textureLoad(bed, first + vec2i(0, 1), layer - 1u, 0).x);
            let d = f32(textureLoad(bed, first + vec2i(1, 1), layer - 1u, 0).x);
            found = mix(mix(a, b, part.x), mix(c, d, part.x), part.y);
        }
    }
    return water.level - (256.0 - found / 128.0 + bottom.raise);
}

// A number from 0 to 1 for a corner of a grid, that repeats after `many` of them.
fn corner_chance(corner: vec2f, many: f32) -> f32 {
    let inside = vec2u(corner - floor(corner / many) * many);
    var n = inside.x * 1597334677u ^ inside.y * 3812015801u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    return f32((n ^ (n >> 16u)) >> 8u) / 16777216.0;
}

// Smooth numbers from -1 to 1 with `many` of them along a sector, and how they change.
fn smooth_chance(place: vec2f, many: f32) -> vec3f {
    let at = place * (many / 1024.0);
    let corner = floor(at);
    let f = at - corner;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = corner_chance(corner, many);
    let b = corner_chance(corner + vec2f(1.0, 0.0), many);
    let c = corner_chance(corner + vec2f(0.0, 1.0), many);
    let d = corner_chance(corner + vec2f(1.0, 1.0), many);
    let bend = a - b - c + d;
    let slope = du * (vec2f(b - a, c - a) + bend * u.yx) * (many / 1024.0);
    return vec3f(a + (b - a) * u.x + (c - a) * u.y + bend * u.x * u.y, slope) * 2.0 - vec3f(1.0, 0.0, 0.0);
}

// How much of something this long, in metres, a pixel still shows.
fn still_seen(size: f32, wide: f32) -> f32 {
    let part = wide / size;
    return exp(-9.0 * part * part);
}

// Ripples in the sand: how they go up along x and z, and their height from -1 to 1. `foot` is a
// pixel along the look and across it, in metres.
fn sand_ripples(place: vec2f, ahead: vec2f, foot: vec2f) -> vec3f {
    // They follow the waves, but nowhere exactly.
    let wide_bends = smooth_chance(place, 180.0);
    let bends = smooth_chance(place + 311.0, 900.0);
    let small_bends = smooth_chance(place + 97.0, 2600.0);
    // A whole number of them fits into a sector.
    let number = round(water.wind * 5600.0) / 1024.0;
    let turn = dot(place, number) + wide_bends.x * 5.0 + bends.x * 1.5 + small_bends.x * 0.42;
    let grows = number + wide_bends.yz * 5.0 + bends.yz * 1.5 + small_bends.yz * 0.42;
    let many = length(grows);
    let size = 1.0 / max(many, 1.0);
    let way = grows / max(many, 1e-3);
    let along = abs(dot(way, ahead));
    let wide = foot.x * along + foot.y * sqrt(max(1.0 - along * along, 0.0));
    // In some places there are none.
    let there = smoothstep(-0.55, 0.25, bends.x + 0.7 * wide_bends.x) * still_seen(size, wide);
    // Narrow crests and wide troughs.
    let angle = turn * TURN;
    let round_one = cos(angle);
    let height = round_one + 0.28 * cos(2.0 * angle);
    let steep = -(sin(angle) + 0.56 * sin(2.0 * angle));
    // As high as a tenth of their length.
    return vec3f(way * steep * 0.24 * there, height * there);
}

// How bright the bed is, compared with even sand. `up` is the way up from its surface as it was
// drawn, and `sun` the part of the light that comes from the sun.
fn sand_shade(place: vec3f, up: vec3f, ahead: vec2f, foot: vec2f, to_sun: vec3f, sun: f32) -> vec3f {
    // Only where the bed is. Other things have their own look.
    let level = smoothstep(0.75, 0.92, up.y) * (1.0 - smoothstep(0.5, 0.9, abs(place.y - bed_at(place.xz))));
    if level <= 0.0 {
        return vec3f(1.0);
    }
    // In a sector, so that it is the same wherever the camera is.
    let here = place.xz + water.corner;
    let ripples = sand_ripples(here, ahead, foot);
    let normal = normalize(vec3f(-ripples.x, 1.0, -ripples.y));
    let facing = max(dot(normal, to_sun), 0.0) / to_sun.y;
    // Troughs see less of the light from above, and heavy dark grains gather there.
    let open = 1.0 + 0.13 * ripples.z;
    var bright = mix(open, facing * (1.0 + 0.05 * ripples.z), sun);
    // Patches, clumps and grains.
    let wide = max(foot.x, foot.y);
    let patches = smooth_chance(here + 43.0, 420.0).x * 0.6 + smooth_chance(here, 130.0).x;
    let clumps = smooth_chance(here + 13.0, 6000.0).x * still_seen(0.17, wide);
    let grains = smooth_chance(here, 40000.0).x * still_seen(0.026, wide);
    bright *= 1.0 + 0.09 * patches + 0.05 * clumps + 0.09 * grains;
    // Weeds and mud in the larger patches make it a little darker and browner.
    let dark = smoothstep(0.35, 1.1, patches);
    // Sand that is always under water is paler than that on the beach: it is ground shells, and
    // nothing has washed the finest part out of it.
    let color = mix(vec3f(1.12, 1.2, 1.5), vec3f(0.80, 0.84, 0.92), dark);
    return mix(vec3f(1.0), bright * color, level * water.sand);
}

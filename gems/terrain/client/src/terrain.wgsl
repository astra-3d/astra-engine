// Draws quarters of pages, each with the same grid of 64 x 64 quads and a skirt around it.

struct Terrain {
    colors: array<vec4f, 8>,
    // The height of 0 and of one step, relative to height 0 of the world.
    floor: f32,
    step: f32,
    // The camera over the ground. `select.rs` says why distances use it.
    above: f32,
    // See `WetGround`. The level is relative to the camera.
    wet_level: f32,
    wet_reach: f32,
    // The material that it has, for `look.wgsl`.
    material: u32,
}

struct Patch {
    corner: vec2f,
    spacing: f32,
    bottom: f32,
    morph: vec2f,
    slot: u32,
    quarter: u32,
    next_slot: u32,
    next_quarter: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terrain: Terrain;
@group(0) @binding(2) var<storage, read> patches: array<Patch>;
@group(0) @binding(3) var heights: texture_2d_array<u32>;
@group(0) @binding(4) var normals: texture_2d_array<f32>;
@group(0) @binding(5) var weights_1: texture_2d_array<f32>;
@group(0) @binding(6) var weights_2: texture_2d_array<f32>;
@group(0) @binding(7) var smooth_sampler: sampler;
@group(0) @binding(8) var shade_map: texture_2d<f32>;
@group(0) @binding(9) var shade_sampler: sampler;
@group(0) @binding(10) var shadow_map: texture_depth_2d_array;
@group(0) @binding(11) var shadow_sampler: sampler_comparison;
@group(0) @binding(12) var<uniform> shadows: Shadows;

const QUADS = 64;
const SIDE = QUADS + 3;
// The part of what a triangle faces the eye that its light must do too.
const AGREES = 0.7;


struct VertexOut {
    @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) place: vec3f,
    // In heights, from the corner of the page.
    @location(1) texel: vec2f,
    @location(2) @interpolate(flat) slot: u32,
    // The same for the page of the next level, and how far this one has turned into it.
    @location(3) next_texel: vec2f,
    @location(4) @interpolate(flat) next_slot: u32,
    @location(5) morph: f32,
}

// What the light and the colour of a place depend on.
struct Ground {
    slope: vec2f,
    first: vec4f,
    second: vec4f,
}

fn ground(texel: vec2f, slot: u32) -> Ground {
    // The middle of a texel is on the place of a height.
    let at = (texel + 0.5) / 129.0;
    let at_weights = (texel * 0.5 + 0.5) / 65.0;
    return Ground(
        textureSampleLevel(normals, smooth_sampler, at, slot, 0.0).xy,
        textureSampleLevel(weights_1, smooth_sampler, at_weights, slot, 0.0),
        textureSampleLevel(weights_2, smooth_sampler, at_weights, slot, 0.0),
    );
}

fn height(texel: vec2i, slot: u32) -> f32 {
    return f32(textureLoad(heights, texel, slot, 0).r);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) patch_index: u32) -> VertexOut {
    let land = patches[patch_index];
    // The outermost ring is the skirt: the edge once more, but lower.
    let ring = vec2i(i32(index) % SIDE, i32(index) / SIDE) - 1;
    let inside = clamp(ring, vec2i(0), vec2i(QUADS));
    let texel = inside + vec2i(vec2u(land.quarter & 1u, land.quarter >> 1u)) * QUADS;

    let along = land.corner + vec2f(texel) * land.spacing;
    let distance = length(vec3f(along.x, terrain.above, along.y));
    let morph = saturate((distance - land.morph.x) / (land.morph.y - land.morph.x));
    // On the next level, this height is in the middle of an edge between two others.
    let odd = texel & vec2i(1);
    let coarse = (height(texel - odd, land.slot) + height(texel + odd, land.slot)) * 0.5;
    let number = mix(height(texel, land.slot), coarse, morph);
    var y = terrain.floor + number * terrain.step;
    if any(ring != inside) {
        // Always a little deeper than the edge, or level ground would have no skirt.
        y = min(y, land.bottom) - land.spacing;
    }

    var out: VertexOut;
    out.place = vec3f(along.x, y - view.camera.y, along.y);
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.texel = vec2f(texel);
    out.slot = land.slot;
    let next_corner = vec2f(vec2u(land.next_quarter & 1u, land.next_quarter >> 1u)) * f32(QUADS);
    out.next_texel = next_corner + vec2f(texel) * 0.5;
    out.next_slot = land.next_slot;
    out.morph = morph;
    return out;
}

// `nearer` is a way towards the eye, in heights.
fn ground_at(in: VertexOut, nearer: vec2f) -> Ground {
    var here = ground(in.texel + nearer, in.slot);
    // Light and colours go over with the shape, or they would jump when pages change places.
    if in.morph > 0.0 {
        let next = ground(in.next_texel + nearer * 0.5, in.next_slot);
        here.slope = mix(here.slope, next.slope, in.morph);
        here.first = mix(here.first, next.first, in.morph);
        here.second = mix(here.second, next.second, in.morph);
    }
    return here;
}

// Whether there is a hole. No way out of the ground is like this in both numbers.
fn is_hole(in: VertexOut) -> bool {
    let nearest = textureLoad(normals, vec2i(round(in.texel)), in.slot, 0).xy;
    return max(nearest.x, nearest.y) < -0.996;
}

fn normal_of(slope: vec2f) -> vec3f {
    return normalize(vec3f(slope.x, sqrt(max(1.0 - dot(slope, slope), 0.0)), slope.y));
}

// A number from 0 to 1 for a corner of a grid.
fn chance(corner: vec2u) -> f32 {
    var n = corner.x * 0x9E3779B1u ^ corner.y * 0x85EBCA77u;
    n = (n ^ (n >> 15u)) * 0x2C1B3C6Du;
    n = (n ^ (n >> 12u)) * 0x297A2D39u;
    return f32((n ^ (n >> 15u)) >> 8u) / 16777216.0;
}

// Smooth bumps from -1 to 1: how they go up along x and z, and how high they are. `many` fit into
// a metre, and has to be a power of two, so that they go on in the next sector.
fn bumps(place: vec2f, many: f32) -> vec3f {
    let at = place * many;
    let corner = floor(at);
    let part = at - corner;
    let soft = part * part * (3.0 - 2.0 * part);
    let steep = 6.0 * part * (1.0 - part);
    let around = u32(1024.0 * many) - 1u;
    let low = vec2u(vec2i(corner)) & vec2u(around);
    let high = (low + 1u) & vec2u(around);
    let a = chance(low);
    let b = chance(vec2u(high.x, low.y));
    let c = chance(vec2u(low.x, high.y));
    let d = chance(high);
    let mixed = a - b - c + d;
    return vec3f(
        2.0 * steep * (vec2f(b, c) - a + mixed * soft.yx),
        2.0 * (a + (b - a) * soft.x + (c - a) * soft.y + mixed * soft.x * soft.y) - 1.0,
    );
}

// What the ground has between two of its heights: how it goes up, and how much brighter it is.
// Bumps that are not much larger than a pixel are left out, or they would flicker.
fn grain(place: vec2f, pixel: f32) -> vec3f {
    var found = vec3f(0.0);
    var many = 4.0;
    for (var i = 1; i < 4; i++) {
        let shown = 1.0 - smoothstep(0.15, 0.5, pixel * many);
        if shown <= 0.0 { break; }
        // Small ones are steeper than large ones, as with grains.
        found += bumps(place, many) * vec3f(0.018, 0.018, 0.022) * f32(i) * shown;
        many *= 4.0;
    }
    return found;
}

// What the land is like where a pixel is.
struct Found {
    here: Ground,
    normal: vec3f,
}

fn find(in: VertexOut, to_eye: vec3f) -> Found {
    let flat_normal = normalize(cross(dpdx(in.place), dpdy(in.place)));
    var here = ground_at(in, vec2f(0.0));
    var normal = normal_of(here.slope);
    // Where a ridge crosses the grid, triangles on this side have a corner on the other one.
    // They would get the light of that side, as a line of dark or bright dashes. So where the
    // land faces the eye much less than its triangle does, it is read a little nearer.
    let agrees = dot(normal, to_eye) / max(abs(dot(flat_normal, to_eye)), 1e-4);
    if agrees < AGREES {
        let far = 1.0 - smoothstep(0.0, AGREES, agrees);
        here = ground_at(in, normalize(-in.place.xz) * far);
        normal = normal_of(here.slope);
    }
    return Found(here, normal);
}

// How wet the ground is, from 0 to 1.
fn wetness(near: vec3f) -> f32 {
    if terrain.wet_reach <= 0.0 {
        return 0.0;
    }
    // Water does not reach equally high everywhere. Whole waves of this fit into a sector.
    let along = (near.xz + view.camera.xz) * (6.28318531 / 1024.0);
    let ragged = 0.08 * sin(dot(along, vec2f(13.0, 7.0))) + 0.06 * sin(dot(along, vec2f(-11.0, 23.0)) + 1.3)
        + 0.03 * sin(dot(along, vec2f(47.0, -41.0)) + 4.0);
    let over = (near.y - terrain.wet_level) / terrain.wet_reach + ragged;
    // Below the water it slowly gets as it is, as nobody sees the shine of wet ground there.
    return (1.0 - smoothstep(0.62, 0.92, over)) * smoothstep(-4.0, -0.5, over);
}

// The light that comes from the ground.
fn shine(near: vec3f, to_eye: vec3f, normal: vec3f, dry: vec3f, dull: f32, metallic: f32) -> vec3f {
    let wet = wetness(near);
    // Light is caught in wet ground, and goes on in it.
    let color = dry * mix(vec3f(1.0), vec3f(0.50, 0.47, 0.44), wet);
    let roughness = mix(dull, min(dull, 0.62), wet);
    let sun = reflect_sun(normal, to_eye, view.sun_direction, color, roughness, metallic);
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, near)
        * sun_shadow(shadow_map, shadow_sampler, shadows, view.sun_direction, near, normal);
    let lamps = reflect_lights(near, normal, to_eye, color, roughness, metallic);
    return color * view.ambient + sun * view.sun_color * reached + lamps;
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    if is_hole(in) { discard; }
    let to_eye = normalize(-in.place);
    let found = find(in, to_eye);
    var normal = found.normal;
    let first = found.here.first;
    let second = found.here.second;
    var color = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        color += first[i] * terrain.colors[i].rgb + second[i] * terrain.colors[i + 4].rgb;
    }
    // Rounding leaves the sum a little off.
    color /= max(dot(first + second, vec4f(1.0)), 0.01);

    // A pixel is this long on the ground.
    let long = vec2f(length(dpdx(in.place)), length(dpdy(in.place)));
    // From the side it is much longer than wide. Something between both blurs less, and is calm.
    let pixel = sqrt(long.x * long.y);
    if pixel < 0.125 {
        let small = grain(in.place.xz + view.camera.xz, pixel);
        normal = normalize(normal - vec3f(small.x, 0.0, small.y));
        color *= 1.0 + small.z;
    }
    return vec4f(shine(in.place, to_eye, normal, color, 0.95, 0.0), 1.0);
}

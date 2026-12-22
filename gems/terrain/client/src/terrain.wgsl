// Draws quarters of pages, each with the same grid of 64 x 64 quads and a skirt around it.

struct Terrain {
    colors: array<vec4f, 8>,
    // The height of 0 and of one step, relative to height 0 of the world.
    floor: f32,
    step: f32,
    // The camera over the ground. `select.rs` says why distances use it.
    above: f32,
}

struct Patch {
    corner: vec2f,
    spacing: f32,
    bottom: f32,
    morph: vec2f,
    slot: u32,
    quarter: u32,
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

const QUADS = 64;
const SIDE = QUADS + 3;

struct VertexOut {
    @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) place: vec3f,
    // In heights, from the corner of the page.
    @location(1) texel: vec2f,
    @location(2) @interpolate(flat) slot: u32,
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
    return out;
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    // The middle of a texel is on the place of a height.
    let at = (in.texel + 0.5) / 129.0;
    let slope = textureSampleLevel(normals, smooth_sampler, at, in.slot, 0.0).xy;
    let normal = normalize(vec3f(slope.x, sqrt(max(1.0 - dot(slope, slope), 0.0)), slope.y));

    let at_weights = (in.texel * 0.5 + 0.5) / 65.0;
    let first = textureSampleLevel(weights_1, smooth_sampler, at_weights, in.slot, 0.0);
    let second = textureSampleLevel(weights_2, smooth_sampler, at_weights, in.slot, 0.0);
    var color = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        color += first[i] * terrain.colors[i].rgb + second[i] * terrain.colors[i + 4].rgb;
    }
    // Rounding leaves the sum a little off.
    color /= max(dot(first + second, vec4f(1.0)), 0.01);

    let sun = reflect_sun(normal, normalize(-in.place), view.sun_direction, color, 0.95, 0.0);
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, in.place);
    return vec4f(color * view.ambient + sun * view.sun_color * reached, 1.0);
}

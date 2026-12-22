// Lays the clouds over the picture.

@group(1) @binding(0) var kept_color: texture_2d<f32>;
@group(1) @binding(1) var kept_ways: texture_2d<f32>;
@group(1) @binding(2) var depths: texture_depth_2d;

// Kilometres. Further than any cloud.
const NOTHING = 900.0;

struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) place: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOut {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return VertexOut(vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0), corner);
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let depth = textureLoad(depths, vec2i(in.position.xy), 0);
    if depth <= 0.0 {
        // Rays go as far as the furthest thing around, so those next to an edge are complete.
        return textureSampleLevel(kept_color, smooth_sampler, in.place, 0.0);
    }
    let away = air.near / depth * length(ray_through(in.place)) * 0.001;
    // How much of the clouds in the four pixels around is in front of this thing.
    let fronts = textureGather(0, kept_ways, smooth_sampler, in.place);
    let backs = textureGather(2, kept_ways, smooth_sampler, in.place);
    let limits = textureGather(3, kept_ways, smooth_sampler, in.place);
    // A ray that has met no cloud up to this thing. If it ended elsewhere, it says nothing.
    let ends_here = select(vec4f(0.0), vec4f(1.0), limits < vec4f(away * 2.0));
    let parts = select(
        saturate((away - fronts) / max(backs - fronts, vec4f(0.001))),
        ends_here,
        fronts >= vec4f(NOTHING),
    );
    if all(parts >= vec4f(1.0)) {
        return textureSampleLevel(kept_color, smooth_sampler, in.place, 0.0);
    }
    if all(parts <= vec4f(0.0)) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let size = vec2f(textureDimensions(kept_color));
    let at = in.place * size - 0.5;
    let first = vec2i(floor(at));
    let f = fract(at);
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        let next = vec2i(i & 1, i >> 1);
        let found = textureLoad(kept_color, clamp(first + next, vec2i(0), vec2i(size) - 1), 0);
        // The order in which `textureGather` returns them.
        let part = parts[array(3, 2, 0, 1)[i]];
        let through = pow(max(found.a, 1e-4), part);
        let share = mix(1.0 - f, f, vec2f(next));
        sum += vec4f(found.rgb * (1.0 - through) / max(1.0 - found.a, 1e-4), through) * share.x * share.y;
    }
    return sum;
}

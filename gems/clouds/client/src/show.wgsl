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
    // How much of the clouds is in front of this thing, from the four rays around.
    let fronts = textureGather(0, kept_ways, smooth_sampler, in.place);
    let backs = textureGather(2, kept_ways, smooth_sampler, in.place);
    let limits = textureGather(3, kept_ways, smooth_sampler, in.place);
    let parts = saturate((away - fronts) / max(backs - fronts, vec4f(0.001)));
    let f = fract(in.place * vec2f(textureDimensions(kept_ways)) - 0.5);
    // The order in which `textureGather` returns them.
    var shares = vec4f((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y));
    shares *= select(vec4f(1.0), vec4f(0.0), fronts >= vec4f(NOTHING));
    let known = dot(shares, vec4f(1.0));
    // Without a cloud on any ray, what is left of one can only be in front of things that the
    // rays have reached.
    var part = select(0.0, 1.0, all(limits < vec4f(away * 2.0)));
    if known > 0.0 {
        part = dot(parts, shares) / known;
    }
    if part <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let found = textureSampleLevel(kept_color, smooth_sampler, in.place, 0.0);
    let through = pow(max(found.a, 1e-4), part);
    return vec4f(found.rgb * (1.0 - through) / max(1.0 - found.a, 1e-4), through);
}

// Makes the next smaller version of a picture for reflections. Needs `air.wgsl`.

@group(1) @binding(0) var larger: texture_2d<f32>;
@group(1) @binding(1) var smaller: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(smaller);
    if any(id.xy >= size) {
        return;
    }
    let middle = (vec2f(id.xy) + 0.5) / vec2f(size);
    // Each of these four stands for four texels, with parts of 1, 3, 3 and 1 along each side.
    // The usual average of 2 x 2 would show squares where a small version is made larger again.
    var sum = vec4f(0.0);
    var parts = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let at = middle + (vec2f(vec2u(i & 1u, i >> 1u)) - 0.5) * 0.75 / vec2f(size);
        // How much of the sky a texel shows: more overhead than at the horizon.
        let flat_part = (at * 2.0 - 1.0) * DISC_ROOM;
        let wide = 1.0 / (1.0 + dot(flat_part, flat_part));
        sum += textureSampleLevel(larger, smooth_sampler, at, 0.0) * wide * wide;
        parts += wide * wide;
    }
    textureStore(smaller, id.xy, sum / parts);
}

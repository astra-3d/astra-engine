// Halves a picture that repeats.

@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var smaller: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(smaller)) {
        return;
    }
    let at = vec2i(id.xy) * 2;
    let sum = textureLoad(larger, at, 0) + textureLoad(larger, at + vec2i(1, 0), 0)
        + textureLoad(larger, at + vec2i(0, 1), 0) + textureLoad(larger, at + vec2i(1, 1), 0);
    textureStore(smaller, id.xy, sum * 0.25);
}

// Halves a picture that repeats up to four times at once.

@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var half_of: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var quarter_of: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var eighth_of: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var sixteenth_of: texture_storage_2d<rgba16float, write>;

var<workgroup> found: array<array<vec4f, 8>, 8>;

// The mean of four that were found, `apart` from each other.
fn mean(at: vec2u, apart: u32) -> vec4f {
    return 0.25 * (found[at.y][at.x] + found[at.y][at.x + apart]
        + found[at.y + apart][at.x] + found[at.y + apart][at.x + apart]);
}

// Levels that a picture does not have are bound to a texture of one texel that nobody reads.
@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_id) local: vec3u) {
    let at = vec2i(id.xy) * 2;
    let first = 0.25 * (textureLoad(larger, at, 0) + textureLoad(larger, at + vec2i(1, 0), 0)
        + textureLoad(larger, at + vec2i(0, 1), 0) + textureLoad(larger, at + vec2i(1, 1), 0));
    found[local.y][local.x] = first;
    if all(id.xy < textureDimensions(half_of)) {
        textureStore(half_of, id.xy, first);
    }
    workgroupBarrier();
    if all(local.xy % 2u == vec2u(0u)) {
        let second = mean(local.xy, 1u);
        found[local.y][local.x] = second;
        if all(id.xy / 2u < textureDimensions(quarter_of)) {
            textureStore(quarter_of, id.xy / 2u, second);
        }
    }
    workgroupBarrier();
    if all(local.xy % 4u == vec2u(0u)) {
        let third = mean(local.xy, 2u);
        found[local.y][local.x] = third;
        if all(id.xy / 4u < textureDimensions(eighth_of)) {
            textureStore(eighth_of, id.xy / 4u, third);
        }
    }
    workgroupBarrier();
    if all(local.xy == vec2u(0u)) {
        let fourth = mean(local.xy, 4u);
        if all(id.xy / 8u < textureDimensions(sixteenth_of)) {
            textureStore(sixteenth_of, id.xy / 8u, fourth);
        }
    }
}

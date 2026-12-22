// The shade of the clouds on the ground: the lowest layer of the volume in `light.wgsl`.

@group(0) @binding(0) var volume: texture_3d<f32>;
@group(0) @binding(1) var volume_sampler: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let place = position.xy / vec2f(768.0, 256.0);
    let lost = textureSampleLevel(volume, volume_sampler, vec3f(place, 0.0), 0.0).r;
    // Light that clouds turn aside only a little still arrives.
    return vec4f(0.8 * exp(-lost) + 0.2 * exp(-lost * 0.15), 0.0, 0.0, 1.0);
}

// For passes after the one of see-through surfaces. Needs `veil.wgsl`.

@group(2) @binding(0) var veil_ends: texture_2d<f32>;
@group(2) @binding(1) var veil_sums: texture_2d<f32>;

// The part of the light from this depth at this pixel that see-through surfaces let through.
fn veil_left_at(pixel: vec2i, depth: f32) -> f32 {
    let at = min(pixel, vec2i(textureDimensions(veil_ends)) - 1);
    let ends = textureLoad(veil_ends, at, 0).xy;
    if ends.x <= 0.0 {
        return 1.0;
    }
    return veil_left(ends, textureLoad(veil_sums, at, 0), depth);
}

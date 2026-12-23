// How to read the picture of `caustics.wgsl`, which has the light at four depths.

// The brightness at a depth in metres, minus 1. `found` has it for 1, 2.5, 6 and 15 m.
fn layered(found: vec4f, depth: f32) -> f32 {
    let more = found - 1.0;
    // Each layer is 2.5 times as deep as the one before it.
    let layer = log2(max(depth, 0.05)) / 1.3219281;
    var light = mix(more.x, more.y, saturate(layer));
    light = mix(light, more.z, saturate(layer - 1.0));
    light = mix(light, more.w, saturate(layer - 2.0));
    // Right under the surface nothing has been gathered yet. Far down, all of it is spread out.
    return light * saturate(depth) * (1.0 - smoothstep(16.0, 60.0, depth));
}

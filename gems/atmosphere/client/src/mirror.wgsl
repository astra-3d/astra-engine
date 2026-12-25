// The sky as surfaces mirror it: clear sky, clouds and skybox in one picture. With what gets smaller
// versions of it in `shrink.wgsl`. Needs `surroundings.wgsl` of the renderer.

@group(1) @binding(0) var mirror_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn mirror(@builtin(global_invocation_id) id: vec3u) {
    let way = mirror_way((vec2f(id.xy) + 0.5) / vec2f(textureDimensions(mirror_out)));
    textureStore(mirror_out, id.xy, vec4f(sky_light_below(way, air.ambient), 1.0));
}

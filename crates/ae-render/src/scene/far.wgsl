// Makes smaller versions of the depth of a picture. Each texel has the farthest depth of the four
// below it, so what is behind a texel is behind everything in it. Depth is 1 close by and 0 at
// infinity.

@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var finer: texture_2d<f32>;
@group(0) @binding(2) var coarser: texture_storage_2d<r32float, write>;
// The size of what is made, and of what it is made from.
@group(0) @binding(3) var<uniform> sizes: vec4u;

@compute @workgroup_size(8, 8)
fn first(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= sizes.xy) {
        return;
    }
    var far = 1.0;
    for (var i = 0u; i < 4u; i++) {
        let at = min(id.xy * 2u + vec2u(i & 1u, i >> 1u), sizes.zw - 1u);
        far = min(far, textureLoad(depth, at, 0));
    }
    textureStore(coarser, id.xy, vec4f(far));
}

@compute @workgroup_size(8, 8)
fn next(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= sizes.xy) {
        return;
    }
    var far = 1.0;
    for (var i = 0u; i < 4u; i++) {
        let at = min(id.xy * 2u + vec2u(i & 1u, i >> 1u), sizes.zw - 1u);
        far = min(far, textureLoad(finer, at, 0).x);
    }
    textureStore(coarser, id.xy, vec4f(far));
}

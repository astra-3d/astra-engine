// The clouds for reflections. Needs `march.wgsl`. `air` and `clouds` are for an eye that is as
// far under the ground as the camera is over it. A level mirror shows what that eye would see
// through the ground.

@group(1) @binding(8) var shade_map: texture_2d<f32>;
@group(1) @binding(9) var picture_out: texture_storage_2d<rgba16float, write>;
// For each tile of 8 x 8 texels, how high its clouds are in kilometres, times how much of it
// they hide, and that part alone.
@group(1) @binding(10) var heights_out: texture_storage_2d<rgba16float, write>;

var<workgroup> heights: array<vec2f, 64>;

// The steps through the air in front of a cloud.
const HAZE_STEPS = 12;

// Rays start at the same places every time, because noise in a mirror would crawl.
@compute @workgroup_size(8, 8)
fn reflected(
    @builtin(global_invocation_id) id: vec3u,
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) index: u32,
) {
    // One of `cell` x `cell` tiles in each frame.
    let tile = group.xy * clouds.cell + clouds.offset;
    heights[index] = follow(tile * 8u + id.xy - group.xy * 8u);
    workgroupBarrier();
    if index == 0u {
        var sum = vec2f(0.0);
        for (var i = 0; i < 64; i++) {
            sum += heights[i] / 64.0;
        }
        textureStore(heights_out, tile, vec4f(sum, 0.0, 0.0));
    }
}

// Makes one texel. Returns what it says about the height of clouds.
fn follow(texel: vec2u) -> vec2f {
    let size = vec2f(textureDimensions(picture_out));
    if any(vec2f(texel) >= size) {
        return vec2f(0.0);
    }
    let at = (vec2f(texel) + 0.5) / size;
    // A little more than the disc, for reading between texels at its edge.
    if length(at * 2.0 - 1.0) * DISC_ROOM > 1.0 + 8.0 / size.x {
        return vec2f(0.0);
    }
    let direction = disc_way(at);
    let met = meet(direction, NOTHING, 0.5);
    if met.through >= 1.0 {
        textureStore(picture_out, texel, vec4f(0.0, 0.0, 0.0, 1.0));
        return vec2f(0.0);
    }
    // The air between the water and the cloud, with the shade of the clouds in it.
    let start = to_height(air.height, direction.y, 0.0).y;
    let way = max(met.away * 0.001 - start, 0.0);
    var sum = Light(vec3f(0.0), vec3f(1.0));
    var before = start;
    for (var i = 1; i <= HAZE_STEPS; i++) {
        let share = f32(i) / f32(HAZE_STEPS);
        let end = start + way * share * share;
        let middle = (before + end) * 0.5;
        let up = height_after(air.height, direction.y, middle) - air.height;
        let place = vec3f(direction.x * middle, up, direction.z * middle) * 1000.0;
        let reached = sun_reaches(shade_map, smooth_sampler, air.shade, air.to_sun, place);
        sum = go_on(sum, direction, before, end, reached);
        before = end;
    }
    let light = met.light * sum.through + sum.light * (1.0 - met.through);
    textureStore(picture_out, texel, vec4f(light, met.through));
    let height = height_after(air.height, direction.y, met.away * 0.001);
    return vec2f(height, 1.0) * (1.0 - met.through);
}

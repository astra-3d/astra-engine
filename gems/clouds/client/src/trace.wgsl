// Follows rays through the clouds: one for each cell of the kept picture. Needs
// `march.wgsl`.

@group(1) @binding(8) var depths: texture_depth_2d;
// Light, and what gets through.
@group(1) @binding(9) var color_out: texture_storage_2d<rgba16float, write>;
// Kilometres to the front, the middle and the back of the clouds, and to what ends the ray.
@group(1) @binding(10) var ways_out: texture_storage_2d<rgba16float, write>;

// Between 0 and 1. Neighbours have other values, and so has a pixel each time it gets a ray:
// all of them together are spread evenly, whichever of them one takes in a row.
fn grain(ray: vec2u) -> f32 {
    let pixel = vec2f(ray * clouds.cell + clouds.offset);
    let still = fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715))));
    let turn = clouds.frame / (clouds.cell * clouds.cell);
    return fract(still + 0.618034 * f32(turn % 1024u));
}

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(color_out);
    if any(id.xy >= size) {
        return;
    }
    // The furthest thing in the part of the screen that this ray stands for.
    let screen = vec2f(textureDimensions(depths));
    let cell = f32(clouds.cell) * screen / clouds.kept_size;
    let first = vec2u(vec2f(id.xy) * cell);
    let last_pixel = min(vec2u(ceil(vec2f(id.xy + 1u) * cell)), vec2u(screen));
    var depth = 1.0;
    // Four at a time.
    for (var y = first.y; y < last_pixel.y; y += 2u) {
        for (var x = first.x; x < last_pixel.x; x += 2u) {
            let four = textureGather(depths, smooth_sampler, vec2f(vec2u(x, y) + 1u) / screen);
            depth = min(depth, min(min(four.x, four.y), min(four.z, four.w)));
        }
    }
    let place = (vec2f(id.xy * clouds.cell + clouds.offset) + 0.5) / clouds.kept_size;
    let ray = ray_through(place);
    let direction = normalize(ray);
    let limit = select(END * 4.0, air.near / max(depth, 1e-12) * length(ray), depth > 0.0);

    let met = meet(direction, limit, grain(id.xy));
    // Air in front of the clouds.
    let haze = haze_before(place, ray, met.away);
    let left = color_left(direction, 0.0, met.away);
    let colored = left * haze.a / max(dot(left, vec3f(1.0 / 3.0)), 1e-6);
    let light = met.light * colored + haze.rgb * (1.0 - met.through);
    textureStore(color_out, id.xy, vec4f(light, met.through));
    textureStore(ways_out, id.xy, vec4f(min(met.front, NOTHING), met.away, met.back, limit) * 0.001);
}

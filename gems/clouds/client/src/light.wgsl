// How much cloud there is between places and the sun.
//
// The volume leans along the light: each of its columns is one ray of the sun. So one walk
// down a column gives the exact value for all its heights, and its lowest texel is the shade
// on the ground. It is finest around the camera, as in `shade.wgsl`.

@group(1) @binding(6) var light_out: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn light(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(light_out);
    if any(id.xy >= size.xy) {
        return;
    }
    let place = (vec2f(id.xy) + 0.5) / vec2f(size.xy);
    let way = shade_way(place, clouds.spread) + air.shade.center;
    let next = shade_way(place + vec2f(1.0, 0.0) / vec2f(size.xy), clouds.spread) + air.shade.center;
    // A step may be long, and then it stands for much of the world.
    let wide = max(length(next - way), min(clouds.thick / f32(size.z) * length(vec3f(shade_slope(air.to_sun), 1.0)), 300.0) * 0.7);
    let slope = shade_slope(air.to_sun);
    let layer = clouds.thick / f32(size.z);
    let step = layer * sqrt(1.0 + dot(slope, slope));
    // With a low sun, one layer is a long way, so more places of it count.
    let parts = clamp(i32(ceil(step / 300.0)), 1, 4);
    // What the high layer has already taken. Most of that comes down anyway, from all sides.
    var sum = 0.0;
    if clouds.high > 0.0 {
        let up = clouds.high_altitude - clouds.bottom;
        let place = clouds.origin.xz + way + slope * max(up, 0.0);
        sum = high_at(place, wide) * clouds.high_dense * 0.5;
    }
    // What is straight above, for the light of the sky.
    var above = 0.0;
    for (var i = i32(size.z) - 1; i >= 0; i--) {
        var lost = 0.0;
        for (var k = 0; k < parts; k++) {
            let h = (f32(i) + (f32(k) + 0.5) / f32(parts)) / f32(size.z);
            let at = way + slope * (h * clouds.thick);
            let weather = weather_at(at, wide);
            if weather.x > 0.0 {
                let dense = body(vec3f(at.x, 0.0, at.y), h, weather, max(wide, layer));
                lost += loss(over(dense, 0.1), h, weather.z) / f32(parts);
            }
        }
        sum += lost * step * 0.5;
        above = above * 0.985 + lost * layer * 0.5;
        textureStore(light_out, vec3u(id.xy, u32(i)), vec4f(sum, above, 0.0, 0.0));
        sum += lost * step * 0.5;
        above += lost * layer * 0.5;
    }
}

// Computes a small picture of the whole sky, and the haze between the camera and places in
// the picture up to 128 km away.

@group(0) @binding(4) var sky_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var haze_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(6) var shade_map: texture_2d<f32>;
@group(0) @binding(7) var shade_sampler: sampler;

@compute @workgroup_size(8, 8)
fn sky(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= vec2u(SKY_SIZE)) {
        return;
    }
    let place = (vec2f(id.xy) + 0.5) / SKY_SIZE;
    let rho = sqrt(max(air.height * (2.0 * GROUND + air.height), 0.0));
    let horizon = acos(clamp(-rho / (GROUND + air.height), -1.0, 1.0));
    let part = place.y * 2.0 - 1.0;
    let angle = select(horizon + (PI - horizon) * part * part, horizon * (1.0 - part * part), part < 0.0);
    let away = place.x * place.x * PI;
    let flat_sun = air.to_sun.xz / max(length(air.to_sun.xz), 1e-6);
    let side = vec2f(-flat_sun.y, flat_sun.x);
    let level = (flat_sun * cos(away) + side * sin(away)) * sin(angle);
    let direction = vec3f(level.x, cos(angle), level.y);

    let ground = to_ground(air.height, direction.y);
    let hits = part > 0.0 && ground >= 0.0;
    let way = select(to_top(air.height, direction.y), ground, hits);
    var sum = Light(vec3f(0.0), vec3f(1.0));
    let steps = 32;
    var before = 0.0;
    for (var i = 1; i <= steps; i++) {
        let share = f32(i) / f32(steps);
        let end = way * share * share;
        sum = go_on(sum, direction, before, end, 1.0);
        before = end;
    }
    if hits {
        let sun_up = sun_after(direction, way);
        let light = sun_at(0.0, sun_up) * max(sun_up, 0.0) / PI + again_at(0.0, sun_up);
        sum.light += sum.through * air.ground * light * air.sun;
    }
    textureStore(sky_out, id.xy, vec4f(sum.light, 1.0));
}

// The sky over the ground as a disc, for reflections. The corners repeat the horizon.
@compute @workgroup_size(8, 8)
fn low_sky(@builtin(global_invocation_id) id: vec3u) {
    let at = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(sky_out)) * 2.0 - 1.0;
    let out = max(length(at), 1.0);
    let flat_part = at / out;
    let square = dot(flat_part, flat_part);
    let direction = normalize(vec3f(2.0 * flat_part.x, 1.0 - square, 2.0 * flat_part.y));
    let way = to_top(air.height, direction.y);
    var sum = Light(vec3f(0.0), vec3f(1.0));
    var before = 0.0;
    for (var i = 1; i <= 32; i++) {
        let share = f32(i) / 32.0;
        let end = way * share * share;
        sum = go_on(sum, direction, before, end, 1.0);
        before = end;
    }
    textureStore(sky_out, id.xy, vec4f(sum.light, 1.0));
}

@compute @workgroup_size(8, 8)
fn haze(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(haze_out);
    if any(id.xy >= size.xy) {
        return;
    }
    let direction = normalize(ray_through((vec2f(id.xy) + 0.5) / vec2f(size.xy)));
    var sum = Light(vec3f(0.0), vec3f(1.0));
    var before = 0.0;
    for (var slice = 0u; slice < size.z; slice++) {
        for (var half = 1; half <= 2; half++) {
            let share = (f32(slice) + f32(half) * 0.5) / SLICES;
            let end = FAR * share * share;
            // Shafts of light: what is under clouds gets less of the sun.
            let at = (before + end) * 500.0;
            let place = vec3f(direction.x * at, 0.0, direction.z * at)
                + vec3f(0.0, (height_after(air.height, direction.y, at * 0.001) - air.height) * 1000.0, 0.0);
            let reached = sun_reaches(shade_map, shade_sampler, air.shade, air.to_sun, place);
            sum = go_on(sum, direction, before, end, reached);
            before = end;
        }
        let through = dot(sum.through, vec3f(1.0 / 3.0));
        textureStore(haze_out, vec3u(id.xy, slice), vec4f(sum.light, through));
    }
}

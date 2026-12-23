// Reads what the sky gem has computed for this frame. Needs `air.wgsl`.

@group(0) @binding(4) var sky_picture: texture_2d<f32>;
@group(0) @binding(5) var haze_volume: texture_3d<f32>;
@group(0) @binding(6) var skybox: texture_cube<f32>;
@group(0) @binding(7) var low_sky_picture: texture_2d<f32>;

// The light of the sky without the sun.
fn sky_light(direction: vec3f) -> vec3f {
    return textureSampleLevel(sky_picture, smooth_sampler, sky_place(direction), 0.0).rgb;
}

// The same as it looks from the ground, wherever the camera is, for reflections. `ambient` is
// the light from everywhere, which is what a closed layer of clouds sends down.
fn sky_light_below(direction: vec3f, ambient: vec3f) -> vec3f {
    if air.skybox == 2u {
        return textureSampleLevel(skybox, smooth_sampler, air.turn * direction, 3.0).rgb * air.skybox_brightness;
    }
    // The sky is a disc in this picture, with the horizon as its edge.
    let at = direction.xz / (1.0 + max(direction.y, 0.0)) * 0.5 + 0.5;
    let clear = textureSampleLevel(low_sky_picture, smooth_sampler, at, 0.0).rgb;
    // Such a layer is three times as bright overhead as at the horizon.
    // Without a sun it is a little bluer than the light on the whole.
    let closed = ambient * vec3f(0.9, 1.0, 1.12) * (3.0 + 6.0 * max(direction.y, 0.0)) / 7.0;
    return mix(clear, closed, air.overcast);
}

// The haze before something in the picture: its light, and in alpha what gets through.
// `place` counts from 0 to 1 from the top left of the picture, `way` is the direction there
// of any length, and `away` the distance in metres.
fn haze_before(place: vec2f, way: vec3f, away: f32) -> vec4f {
    let slice = sqrt(min(away * 0.001 / FAR, 1.0)) * SLICES;
    let found = textureSampleLevel(haze_volume, smooth_sampler, vec3f(place, (slice - 0.5) / SLICES), 0.0);
    // Within the first slice there is less of it the closer things are.
    let part = min(slice * slice, 1.0);
    let through = 1.0 - (1.0 - found.a) * part;
    if air.skybox == 2u {
        // Air takes the colour of the picture close to the horizon, without its details.
        let level = air.turn * vec3f(way.x, max(way.y, 0.1 * length(way)), way.z);
        let light = textureSampleLevel(skybox, smooth_sampler, level, 5.0).rgb * air.skybox_brightness;
        return vec4f(light * (1.0 - through), through);
    }
    return vec4f(found.rgb * part, through);
}

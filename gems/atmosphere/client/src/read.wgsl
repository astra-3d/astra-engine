// Reads what the sky gem has computed for this frame. Needs `air.wgsl`.

@group(0) @binding(4) var sky_picture: texture_2d<f32>;
@group(0) @binding(5) var haze_volume: texture_3d<f32>;
@group(0) @binding(6) var skybox: texture_cube<f32>;
// The clear sky from the ground, and the light of clouds before it, with what gets through in
// alpha. See `disc_place`.
@group(0) @binding(7) var low_sky_picture: texture_2d<f32>;
@group(0) @binding(8) var cover_picture: texture_2d<f32>;

// The light of the sky without the sun.
fn sky_light(direction: vec3f) -> vec3f {
    return textureSampleLevel(sky_picture, smooth_sampler, sky_place(direction), 0.0).rgb;
}

// The same as it looks from the ground, wherever the camera is, for reflections, with the clouds
// that a level mirror under the camera would show. `ambient` is the light from everywhere,
// which is what a closed layer of clouds sends down.
fn sky_light_below(direction: vec3f, ambient: vec3f) -> vec3f {
    return low_sky(direction, direction, ambient, 0.0, 0.0);
}

// The average of it over all directions within `spread` radians, for rough water.
fn sky_light_below_blurred(direction: vec3f, ambient: vec3f, spread: f32) -> vec3f {
    // Clouds are nearer to the water than to the eye of their picture.
    let part = air.cover_height / max(air.cover_height + air.cover_depth, 1e-3);
    return low_sky(direction, direction, ambient, spread, spread * part);
}

// The same as it looks from a place on the water, in metres relative to the camera. Clouds are
// where they are in the world, so other water sees other clouds overhead.
fn sky_light_from(place: vec3f, direction: vec3f, ambient: vec3f, spread: f32) -> vec3f {
    if air.cover_height <= 0.0 {
        return low_sky(direction, direction, ambient, spread, spread);
    }
    let height = max(air.height + place.y * 0.001, 0.0);
    // Far away, up is another direction.
    let up = max(direction.y, 0.0) + dot(direction.xz, place.xz) * 0.001 / GROUND;
    // The way from there to the clouds, as in `to_height` of the clouds, in metres.
    let b = (GROUND + height) * up;
    let c = max(air.cover_height - height, 0.0) * (2.0 * GROUND + air.cover_height + height);
    let way = (sqrt(b * b + c) - b) * 1000.0;
    // And from the eye of the picture.
    let seen = place + direction * way + vec3f(0.0, (air.height + air.cover_depth) * 1000.0, 0.0);
    let far = max(length(seen), 1.0);
    return low_sky(direction, seen / far, ambient, spread, spread * way / far);
}

fn low_sky(direction: vec3f, to_cover: vec3f, ambient: vec3f, spread: f32, cover_spread: f32) -> vec3f {
    var light: vec3f;
    if air.skybox == 2u {
        let texels = f32(textureDimensions(skybox).x) * 2.0 / PI;
        let level = max(log2(max(spread * texels, 1e-6)), 3.0);
        light = textureSampleLevel(skybox, smooth_sampler, air.turn * direction, level).rgb * air.skybox_brightness;
    } else {
        let level = disc_level(direction, spread, f32(textureDimensions(low_sky_picture).x));
        light = textureSampleLevel(low_sky_picture, smooth_sampler, disc_place(direction), level).rgb;
    }
    if air.cover_height > 0.0 {
        let level = disc_level(to_cover, cover_spread, f32(textureDimensions(cover_picture).x));
        let cover = textureSampleLevel(cover_picture, smooth_sampler, disc_place(to_cover), level);
        return light * cover.a + cover.rgb;
    }
    if air.skybox == 2u {
        return light;
    }
    // Nobody has drawn what hides the sky. A closed layer of clouds is three times as bright
    // overhead as at the horizon. Without a sun it is a little bluer than the light on the whole.
    let closed = ambient * vec3f(0.9, 1.0, 1.12) * (3.0 + 6.0 * max(direction.y, 0.0)) / 7.0;
    return mix(light, closed, air.overcast);
}

// Which version of a picture for reflections has the average within `spread` radians. The
// picture has `size` texels along a side.
fn disc_level(direction: vec3f, spread: f32, size: f32) -> f32 {
    let texels = spread * size / (2.0 * DISC_ROOM * (1.0 + max(direction.y, 0.0)));
    // A texel of a version spreads as much as an even circle that is 1.29 times as wide to
    // each side: `shrink.wgsl` adds a variance of 0.75 each time, and reading between texels
    // 1/6.
    return max(log2(max(texels, 1e-6) / 1.29), 0.0);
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

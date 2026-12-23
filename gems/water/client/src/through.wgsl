// Light on its way through water. Needs `common.wgsl`.

// How much light bends on its way out of water.
const WATER_BENDS = 1.333;
// The cosine of the angle at which light from below no longer gets out.
const LAST_ANGLE = 0.661;
// Over how many metres of depth water fades in at its edge.
const SOFT_EDGE = 0.12;

// The way that the sun takes in the water, pointing up.
fn sun_in_water() -> vec3f {
    let sun = view.sun_direction;
    let level = sun.xz / WATER_BENDS;
    return vec3f(level.x, sqrt(max(1.0 - dot(level, level), 0.3)), level.y);
}

// The part of the light of the sun and the sky that is left under `depth` metres of water.
// `reached` is the part of the sun that gets through the clouds.
fn light_under(depth: f32, reached: f32) -> vec3f {
    let sun = view.sun_color * reached * max(view.sun_direction.y, 0.0);
    return (sun + view.ambient) * exp(-water.absorb * depth * 1.2);
}

// How much brighter waves make the sun at a place this deep. 1 on average.
fn caustic(place: vec2f, depth: f32, wide: f32) -> f32 {
    return caustic_like(place, depth, wide, depth);
}

// The same as sharp as it is at another depth.
fn caustic_like(place: vec2f, down: f32, wide: f32, depth: f32) -> f32 {
    let way = sun_in_water();
    let at = (place + water.corner + way.xz / way.y * down) / 32.0;
    // The sun is not a point, and small waves blur what is far below them.
    let level = log2(max(max(wide, 0.012 * depth) * 16.0, 1.0));
    let found = textureSampleLevel(caustic_picture, wave_sampler, at, level).rgb;
    let layer = log2(max(depth, 0.05)) * 0.5;
    var light = mix(1.0, found.r, saturate(depth * 1.5));
    light = mix(light, found.g, saturate(layer));
    light = mix(light, found.b, saturate((layer - 1.0) * 1.26));
    let shown = water.caustics * (1.0 - smoothstep(12.0, 40.0, depth));
    return max(1.0 + (light - 1.0) * shown, 0.0);
}

// What a place under water looks like from close by, if `color` is how it was drawn dry.
fn wet(color: vec3f, place: vec3f, depth: f32, reached: f32) -> vec3f {
    let sun = dot(view.sun_color, vec3f(0.33)) * max(view.sun_direction.y, 0.0) * reached;
    let share = sun / max(sun + dot(view.ambient, vec3f(0.33)), 1e-5);
    let wide = length(place) * water.pixel;
    let bright = 1.0 + share * (caustic(place.xz, depth, wide) - 1.0);
    return color * bright * exp(-water.absorb * depth * 1.2);
}

// The light that water sends along a way of this length to an eye `depth` metres down.
// `reached` is the part of the sun that gets through the clouds.
fn glow_along(direction: vec3f, depth: f32, long: f32, reached: f32) -> vec3f {
    // Light gets less with the depth and on its way to the eye, so the sum over the way is a
    // formula.
    let gone = water.absorb * max(1.0 - 1.2 * direction.y, 0.15);
    let sum = (1.0 - exp(-gone * long)) * water.absorb / gone;
    // More light goes on in nearly the same direction than to the sides.
    let to_sun = 0.5 + 0.5 * dot(direction, sun_in_water());
    let ahead = to_sun * to_sun * to_sun * to_sun;
    return water.glow * light_under(depth, reached) * sum * (0.7 + 1.6 * ahead * ahead);
}

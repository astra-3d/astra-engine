// Light on its way through water. Needs `common.wgsl` and `layers.wgsl`.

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

// How much brighter waves make the sun at a place this deep. 1 on average. `wide` is how many
// metres of the ground are in a pixel.
fn caustic(place: vec2f, depth: f32, wide: f32) -> f32 {
    let way = sun_in_water();
    let at = (place + water.corner + way.xz / way.y * depth) / 32.0;
    // The sun is not a point, and small waves blur what is far below them.
    let texels = f32(textureDimensions(caustic_picture).x) / 32.0;
    let level = log2(max(max(wide, 0.01 * depth) * texels, 1.0));
    let found = textureSampleLevel(caustic_picture, wave_sampler, at, level);
    return max(1.0 + layered(found, depth) * water.caustics, 0.0);
}

// What a place under water looks like from close by, if `color` is how it was drawn dry.
fn wet(color: vec3f, place: vec3f, depth: f32, reached: f32) -> vec3f {
    let sun = dot(view.sun_color, vec3f(0.33)) * max(view.sun_direction.y, 0.0) * reached;
    let share = sun / max(sun + dot(view.ambient, vec3f(0.33)), 1e-5);
    let wide = length(place) * water.pixel;
    let bright = 1.0 + share * (caustic(place.xz, depth, wide) - 1.0);
    return color * bright * exp(-water.absorb * depth * 1.2);
}

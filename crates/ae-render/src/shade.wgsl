// How much sunlight gets through what floats over the ground. `shade.rs` explains it.

struct Shade {
    // The place that the map has in its middle, along x and z, relative to the camera.
    center: vec2f,
    // How far the finest level goes from there, to each side.
    spread: f32,
    // The thickness of the layer that takes the light. 0 without one.
    thick: f32,
    // The bottom of that layer, relative to the camera.
    bottom: f32,
}

// The map has square levels side by side, the finest first. Each goes this many times as far as
// the one before it, with as many texels.
const SHADE_LEVELS = 3;
const SHADE_GROWS = 5.0;
// With a lower sun, light does not come from further to the side.
const SHADE_LOWEST_SUN = 0.08;

// How far a level goes to each side.
fn shade_reach(level: f32, spread: f32) -> f32 {
    return spread * pow(SHADE_GROWS, level);
}

// Which level is right for a place this far from the camera. In between, both levels count.
// This goes by the camera and not by the middle of the map, which moves in jumps.
fn shade_level(far: f32, spread: f32) -> f32 {
    var level = 0.0;
    for (var i = 0; i < SHADE_LEVELS - 1; i++) {
        level += saturate((far / shade_reach(f32(i), spread) - 0.6) / 0.15);
    }
    return level;
}

// Where a place is in the map. `way` is from the middle, and `level` a whole number.
fn shade_place(way: vec2f, spread: f32, level: f32) -> vec2f {
    let at = clamp(way / shade_reach(level, spread) * 0.5 + 0.5, vec2f(0.004), vec2f(0.996));
    return vec2f((at.x + level) / f32(SHADE_LEVELS), at.y);
}

// The inverse, for a place within one level.
fn shade_way(at: vec2f, spread: f32, level: f32) -> vec2f {
    return (at * 2.0 - 1.0) * shade_reach(level, spread);
}

// How far light goes to the side on its way up by one metre.
fn shade_slope(sun: vec3f) -> vec2f {
    return sun.xz / max(sun.y, SHADE_LOWEST_SUN);
}

// The part of the sunlight that gets to a place, relative to the camera.
fn sun_reaches(map: texture_2d<f32>, map_sampler: sampler, shade: Shade, sun: vec3f, place: vec3f) -> f32 {
    if shade.thick <= 0.0 {
        return 1.0;
    }
    let up = shade.bottom - place.y;
    let base = place.xz + shade_slope(sun) * up;
    let way = base - shade.center;
    let level = shade_level(length(base), shade.spread);
    let fine = floor(level);
    var reached = textureSampleLevel(map, map_sampler, shade_place(way, shade.spread, fine), 0.0).r;
    if level > fine {
        let next = textureSampleLevel(map, map_sampler, shade_place(way, shade.spread, fine + 1.0), 0.0).r;
        reached = mix(reached, next, level - fine);
    }
    // The map is for places under the layer. Over it there is no shade.
    return mix(reached, 1.0, saturate(-up / shade.thick));
}

// How much sunlight gets through what floats over the ground. `shade.rs` explains it.

struct Shade {
    // The place that the map has in its middle, along x and z, relative to the camera.
    center: vec2f,
    // Texels in the middle are this many metres apart, times half the texels of a side.
    spread: f32,
    // The thickness of the layer that takes the light. 0 without one.
    thick: f32,
    // The bottom of that layer, relative to the camera.
    bottom: f32,
}

// Texels are closest in the middle of the map, and far apart at its edge.
const SHADE_PRESSED = 0.947;
// With a lower sun, light does not come from further to the side.
const SHADE_LOWEST_SUN = 0.08;

fn shade_place(way: vec2f, spread: f32) -> vec2f {
    return way / (spread + length(way) * SHADE_PRESSED) * 0.5 + 0.5;
}

// The inverse.
fn shade_way(place: vec2f, spread: f32) -> vec2f {
    let at = place * 2.0 - 1.0;
    return at * spread / max(1.0 - length(at) * SHADE_PRESSED, 0.01);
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
    let way = place.xz + shade_slope(sun) * up - shade.center;
    let reached = textureSampleLevel(map, map_sampler, shade_place(way, shade.spread), 0.0).r;
    // The map is for places under the layer. Over it there is no shade.
    return mix(reached, 1.0, saturate(-up / shade.thick));
}

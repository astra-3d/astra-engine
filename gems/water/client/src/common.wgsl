// What all shaders of the water read. Needs `scene.wgsl`. `draw.rs` has the same layout.

struct Water {
    // The variance of the slopes of a real sea along the wind and across it.
    rough: vec2f,
    // The part of it that is in the picture of short waves.
    short_rough: vec2f,
    // The direction of the wind.
    wind: vec2f,
    // The camera in its sector.
    corner: vec2f,
    deep: vec3f,
    // The height of the water at rest, relative to the camera.
    level: f32,
    crest: vec3f,
    // How many waves there are, and how many of them are not in the picture of short ones.
    count: u32,
    long_count: u32,
    // One divided by the height that high waves reach.
    high: f32,
    // How wide a pixel is one metre away.
    pixel: f32,
    // See `Reach` in `select.rs`.
    root: f32,
    // See `foam.rs`.
    foam_scale: vec2f,
    foam_limit: vec2f,
    foam: vec3f,
    // Whether there is a picture of what lies behind the water.
    see: f32,
    // How much light a metre of water takes.
    absorb: vec3f,
    caustics: f32,
    // The ways through the picture, as in `Rays`.
    corner_way: vec3f,
    near: f32,
    across_way: vec3f,
    shafts: f32,
    down_way: vec3f,
    // The pixels of the picture.
    pixels_x: f32,
    // The light that water sends to the eye when one is in it.
    glow: vec3f,
    pixels_y: f32,
}

// Longest first.
struct Wave {
    // How many times it fits into a metre.
    times: vec2f,
    // How far it has come at the camera, in turns.
    turn: f32,
    height: f32,
    // How far it moves the water to the side.
    aside: vec2f,
    size: f32,
    // How far it turns while foam lasts, in radians.
    late: f32,
}

struct Square {
    corner: vec2f,
    spacing: f32,
    range: f32,
}

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var<uniform> water: Water;
@group(1) @binding(2) var<storage, read> waves: array<Wave>;
@group(1) @binding(3) var<storage, read> squares: array<Square>;
@group(1) @binding(4) var shade_map: texture_2d<f32>;
@group(1) @binding(5) var shade_sampler: sampler;
@group(1) @binding(6) var short_slopes: texture_2d<f32>;
@group(1) @binding(7) var wave_sampler: sampler;
@group(1) @binding(8) var ripple_slopes: texture_2d<f32>;
@group(1) @binding(9) var foam_threads: texture_2d<f32>;
@group(1) @binding(10) var caustic_picture: texture_2d<f32>;

const SIDE = 17u;
const TURN = 6.28318531;
// Closer than this, the world is drawn flat, as the land is. Beyond, the sea goes down to
// where the sky ends.
const FLAT = 20000.0;
const EARTH = 6360000.0;
// Smaller slopes than these are always there. They keep the image of the sun from being a point.
const LEAST_ROUGH = 0.0015;
const LEAST_FACING = 0.03;
// As in `foam.rs`.
const RAGGED = 0.15;
const SOFT = vec2f(0.1, 0.5);
// Where the chance of foam is less, there is none.
const LEAST_FOAM = 0.004;

fn across_of(way: vec2f) -> vec2f {
    return vec2f(-way.y, way.x);
}

// What part of light a surface of water sends back, for the cosine to its normal.
fn mirrored(cosine: f32) -> f32 {
    let rest = 1.0 - saturate(cosine);
    let square = rest * rest;
    return 0.02 + 0.98 * square * square * rest;
}

// How much facets hide each other, for the slope of a ray and the variance along it.
fn hidden(cosine: f32, variance: f32) -> f32 {
    let steep = cosine / sqrt(max(2.0 * variance * (1.0 - cosine * cosine), 1e-8));
    if steep > 1.6 {
        return 0.0;
    }
    return (1.0 - 1.259 * steep + 0.396 * steep * steep) / (3.535 * steep + 2.181 * steep * steep);
}

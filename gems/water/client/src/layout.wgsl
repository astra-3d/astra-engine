// What all shaders of the water share. Each has a uniform `water`. `draw.rs` has the same layout.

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
    square_count: u32,
    // Whether there are wakes, and the middles of their two pictures.
    wakes: u32,
    wake_near: vec2f,
    wake_far: vec2f,
    // Seconds, which begin again after 3276.8.
    time: f32,
    // How high waves are that run to the shore, in metres.
    surf: f32,
    // How much light a metre of water turns aside.
    scatter: vec3f,
    // How strong ripples in the sand of the bed are.
    sand: f32,
    // 2 pi divided by the length of the waves of the open sea with the most energy.
    surf_number: f32,
    spray: f32,
    // The lowest places of the two squares of water that flows, relative to the camera, and how
    // much of each is shown: first the small one. See `wash_seen.wgsl`.
    wash_low: vec2f,
    wash: f32,
    wash_wide: f32,
    wash_wide_low: vec2f,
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

// A point of the grid, moved by the waves.
struct Point {
    // Relative to the camera.
    place: vec3f,
    // The slopes, two numbers of 16 bits each here and below.
    slope: u32,
    shown: u32,
    // Height (half), four times the beach grade and contact weight (unorm8).
    height: u32,
    push: u32,
    push_hidden: u32,
    // The depth and the height of the open sea before adding surf.
    shore: u32,
    // The way there, shorter far away from land.
    towards: u32,
    // How many seconds waves need from here to the shore.
    time: f32,
    // The waves that run there. See `packed_traits` in `surf.wgsl`.
    traits: array<vec2u, 4>,
    // See `remains_of` there. The first two are one number.
    remains: u32,
    carried: f32,
    // Horizontal discharge (two halves) and sheet thickness. Fits in the
    // last eight bytes of the 96-byte point.
    discharge: u32,
    thickness: f32,
}

struct Square {
    corner: vec2f,
    spacing: f32,
    range: f32,
}

// For how many seconds of its way the top of flowing water is ahead. It makes waves lean forwards.
const LEANS = 0.16;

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

// How long and wide a pixel is on the water, in metres. `facing` is the cosine to its normal.
fn footprint(away: f32, facing: f32) -> vec2f {
    // Textures blur a little more than the average of a pixel. With less than this, waves far
    // away begin to flicker.
    let wide = away * water.pixel * 0.75;
    return vec2f(wide / max(facing, 0.02), wide);
}

// How much of the short waves' light comes from the points of the grid. There are enough of
// them this close.
fn near_part(away: f32) -> f32 {
    return 1.0 - smoothstep(48.0, 96.0, away);
}

// Where the water of a point is without waves.
fn at_rest(square: Square, index: u32) -> vec2f {
    let point = vec2u(index % SIDE, index / SIDE);
    let rest = square.corner + vec2f(point) * square.spacing;
    let far = length(vec3f(rest.x, water.level, rest.y));
    // Points that the next level does not have move onto those that it has.
    let morph = saturate((far / square.range - 0.85) / 0.14);
    return rest - vec2f(point & vec2u(1u)) * square.spacing * morph;
}

// What air does to light. `air.rs` explains it and has the same formulas. Kilometres. Needs
// `shade.wgsl`.

struct Air {
    molecules: vec3f,
    dust: f32,
    ozone: vec3f,
    dust_takes: f32,
    // The light outside of the air, times pi.
    sun: vec3f,
    // The camera over the ground.
    height: f32,
    to_sun: vec3f,
    // How far away things are that are drawn with a depth of 1, in metres.
    near: f32,
    ground: vec3f,
    // How far under the ground the eye of `cover_picture` is, in kilometres.
    cover_depth: f32,
    // Makes the light of the molecules brighter, for the eye only. 1 is real air.
    tint: vec3f,
    // The light of the whole sky on the ground, with the clouds.
    ambient: vec3f,
    // The way through the top left corner of the picture, and from there to the others.
    corner: vec3f,
    across: vec3f,
    down: vec3f,
    // From directions in the world to those of the skybox.
    turn: mat3x3f,
    // 0 without one, 1 behind the air, 2 in place of the sky.
    skybox: u32,
    skybox_brightness: f32,
    // How much of the sky is hidden by clouds.
    overcast: f32,
    // How high over the ground the things in `cover_picture` are, in kilometres. 0 without any.
    cover_height: f32,
    // In metres, relative to the camera.
    shade: Shade,
}

@group(0) @binding(0) var<uniform> air: Air;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var through_table: texture_2d<f32>;
@group(0) @binding(3) var again_table: texture_2d<f32>;

const PI = 3.14159265;
const GROUND = 6360.0;
const TOP = 100.0;
const SUN_RADIUS = 0.00465;
// How far haze is computed. Beyond, it stays the same.
const FAR = 128.0;
const SLICES = 32.0;
const SKY_SIZE = vec2f(192.0, 108.0);
// Pictures for reflections show the sky as a disc, with the horizon as a circle. So much wider
// than the disc is the picture. What is outside is the sky once more, mirrored at the horizon,
// so that smaller versions of the picture have no edge there.
const DISC_ROOM = 1.2;

fn to_top(height: f32, up: f32) -> f32 {
    let b = (GROUND + height) * up;
    let c = (height - TOP) * (2.0 * GROUND + height + TOP);
    return -b + sqrt(max(b * b - c, 0.0));
}

// Negative if the ray does not meet the ground.
fn to_ground(height: f32, up: f32) -> f32 {
    let b = (GROUND + height) * up;
    let c = height * (2.0 * GROUND + height);
    let root = b * b - c;
    if up >= 0.0 || root < 0.0 {
        return -1.0;
    }
    return c / (sqrt(root) - b);
}

fn height_after(height: f32, up: f32, way: f32) -> f32 {
    let more = height * (2.0 * GROUND + height) + 2.0 * (GROUND + height) * up * way + way * way;
    return max(more / (sqrt(max(GROUND * GROUND + more, 0.0)) + GROUND), 0.0);
}

// The first and last texels are for 0 and 1.
fn texel_middles(at: vec2f, size: vec2f) -> vec2f {
    return (saturate(at) * (size - 1.0) + 0.5) / size;
}

fn sun_at(height: f32, sun_up: f32) -> vec3f {
    let rho = sqrt(max(height * (2.0 * GROUND + height), 0.0));
    let horizon = -rho / (GROUND + height);
    let visible = smoothstep(-SUN_RADIUS, SUN_RADIUS, sun_up - horizon);
    return visible * through_all(height, sun_up);
}

fn again_at(height: f32, sun_up: f32) -> vec3f {
    let at = texel_middles(vec2f(sun_up * 0.5 + 0.5, height / TOP), vec2f(32.0));
    return textureSampleLevel(again_table, smooth_sampler, at, 0.0).rgb;
}

// What gets through all of the air above a height.
fn through_all(height: f32, up: f32) -> vec3f {
    let rho = sqrt(max(height * (2.0 * GROUND + height), 0.0));
    let edge = sqrt(TOP * (2.0 * GROUND + TOP));
    let least = TOP - height;
    let x = (to_top(height, up) - least) / (rho + edge - least);
    let at = texel_middles(vec2f(x, rho / edge), vec2f(256.0, 64.0));
    return textureSampleLevel(through_table, smooth_sampler, at, 0.0).rgb;
}

fn sun_after(direction: vec3f, way: f32) -> f32 {
    let end = GROUND + height_after(air.height, direction.y, way);
    let sun_up = way * dot(direction, air.to_sun) + (GROUND + air.height) * air.to_sun.y;
    return clamp(sun_up / end, -1.0, 1.0);
}

struct Light {
    light: vec3f,
    through: vec3f,
}

// Adds the light and the loss of the air between two places on a ray from the camera.
// `reached` is the part of the sunlight that gets there through clouds.
fn go_on(so_far: Light, direction: vec3f, start: f32, end: f32, reached: f32) -> Light {
    let at = (start + end) * 0.5;
    let height = height_after(air.height, direction.y, at);
    let sun_up = sun_after(direction, at);
    let along = dot(direction, air.to_sun);

    let thin = exp(-height / 1.2);
    let molecules = air.molecules * exp(-height / 8.0);
    let dust = air.dust * thin;
    let ozone = air.ozone * max(1.0 - abs(height - 25.0) / 15.0, 0.0);
    let lost = molecules + dust + air.dust_takes * thin + ozone;

    let g = 0.8;
    let round = 3.0 / (16.0 * PI) * (1.0 + along * along);
    let forward = 3.0 * (1.0 - g * g) * (1.0 + along * along)
        / (8.0 * PI * (2.0 + g * g) * pow(1.0 + g * g - 2.0 * g * along, 1.5));
    // Light that was turned aside before comes from everywhere, so single clouds do not
    // matter to it, but a closed layer does.
    let around = 1.0 - air.overcast * 0.75 * (1.0 - reached);
    // The tint is for the blue overhead. A long way through air takes the blue out of its
    // light, and with the whole tint the horizon would be too bright, and green.
    let near = dot(so_far.through, vec3f(1.0 / 3.0));
    let seen = molecules * mix(min(air.tint, vec3f(1.7, 1.4, 1.6)), air.tint, near);
    let light = (seen * round + dust * forward) * sun_at(height, sun_up) * reached
        + (seen + dust) * again_at(height, sun_up) * around;
    let after = exp(-lost * (end - start));
    var out: Light;
    out.light = so_far.light + so_far.through * light * air.sun * (1.0 - after) / max(lost, vec3f(1e-9));
    out.through = so_far.through * after;
    return out;
}

fn ray_through(place: vec2f) -> vec3f {
    return air.corner + air.across * place.x + air.down * place.y;
}

// Where a direction is in the picture of the sky. Half of it is above the horizon, and most
// of its rows are close to it.
fn sky_place(direction: vec3f) -> vec2f {
    let rho = sqrt(max(air.height * (2.0 * GROUND + air.height), 0.0));
    let horizon = acos(clamp(-rho / (GROUND + air.height), -1.0, 1.0));
    let angle = acos(clamp(direction.y, -1.0, 1.0));
    var y: f32;
    if angle < horizon {
        y = 0.5 - 0.5 * sqrt(1.0 - angle / horizon);
        y = min(y, 0.5 - 0.5 / SKY_SIZE.y);
    } else {
        y = 0.5 + 0.5 * sqrt((angle - horizon) / (PI - horizon));
        y = max(y, 0.5 + 0.5 / SKY_SIZE.y);
    }
    let flat_ray = direction.xz / max(length(direction.xz), 1e-6);
    let flat_sun = air.to_sun.xz / max(length(air.to_sun.xz), 1e-6);
    // Both sides of the sun look the same, and close to it there are more columns.
    let away = acos(clamp(dot(flat_ray, flat_sun), -1.0, 1.0));
    return vec2f(sqrt(away / PI), y);
}

// Where a direction is in a picture for reflections. Circles in the sky are circles there.
fn disc_place(direction: vec3f) -> vec2f {
    return direction.xz / ((1.0 + max(direction.y, 0.0)) * 2.0 * DISC_ROOM) + 0.5;
}

// The inverse, for all places in the picture.
fn disc_way(at: vec2f) -> vec3f {
    let flat_part = (at * 2.0 - 1.0) * DISC_ROOM;
    let square = dot(flat_part, flat_part);
    return vec3f(2.0 * flat_part.x, abs(1.0 - square), 2.0 * flat_part.y) / (1.0 + square);
}

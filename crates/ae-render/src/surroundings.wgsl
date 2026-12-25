// What surfaces have of the sky around them. `surroundings.rs` says where it is from.

// The picture of the sky is a disc with the horizon as a circle, and so much wider than it. What
// is outside is the sky once more, mirrored at the horizon, so that smaller versions have no edge.
const MIRROR_ROOM: f32 = 1.2;
// How haze is cut into slices: this many until so many metres, closer together near the camera.
const HAZE_SLICES: f32 = 32.0;
const HAZE_END: f32 = 128000.0;

// Where a direction above the horizon is in that picture.
fn mirror_place(way: vec3f) -> vec2f {
    return way.xz / ((1.0 + way.y) * 2.0 * MIRROR_ROOM) + 0.5;
}

// The inverse, for all places in the picture.
fn mirror_way(at: vec2f) -> vec3f {
    let level = (at * 2.0 - 1.0) * MIRROR_ROOM;
    let square = dot(level, level);
    return vec3f(2.0 * level.x, abs(1.0 - square), 2.0 * level.y) / (1.0 + square);
}

// How far the light that a surface mirrors is spread, as the radius of an even circle in radians.
// It has the mean angle of the shine of `reflect_sun`, up to 0.03.
fn mirror_spread(roughness: f32) -> f32 {
    let a = roughness * roughness;
    return 5.0 * a / (1.0 + 2.9 * a);
}

// The sky in a direction, and the light of the ground below the horizon.
fn sky_around(picture: texture_2d<f32>, between: sampler, ground: vec3f, way: vec3f, spread: f32) -> vec3f {
    let up = vec3f(way.x, abs(way.y), way.z);
    let size = f32(textureDimensions(picture).x);
    let texels = spread * size / (2.0 * MIRROR_ROOM * (1.0 + up.y));
    // A texel of a smaller version stands for a circle that is 1.29 times as wide to each side.
    let level = log2(max(texels, 1e-6) / 1.29);
    let sky = textureSampleLevel(picture, between, mirror_place(up), max(level, 0.0)).rgb;
    let edge = max(spread, 0.02);
    return mix(sky, ground, smoothstep(-edge, edge, -way.y));
}

// What stands in where nobody drew a sky: brighter at the horizon, and dark ground. All of it
// together is about as much light as an even sky.
fn plain_sky(ambient: vec3f, way: vec3f, spread: f32) -> vec3f {
    let sky = mix(1.35, 0.8, sqrt(max(way.y, 0.0)));
    let edge = max(spread, 0.05);
    return ambient * mix(0.35, sky, smoothstep(-edge, edge, way.y));
}

// How much of the light from around a surface mirrors: a line and a curve that were fitted to the
// sum of `reflect_sun` over all directions, with what bounces more than once.
fn mirror_share(n_eye: f32, straight: vec3f, roughness: f32) -> vec3f {
    let all = 1.0 - roughness * roughness * (0.6 + 0.12 * n_eye);
    let edge = pow(1.0 - n_eye, 4.16 - 1.49 * roughness)
        * max(0.946 + roughness * (1.375 * roughness - 2.265), 0.0);
    let once = straight * max(all - edge, 0.0) + edge;
    return once * (1.0 + straight * (1.0 / all - 1.0));
}

// The light of the air in front of something, and in alpha what gets through it. `at` is the place
// in the picture, from 0 to 1.
fn haze_in(volume: texture_3d<f32>, between: sampler, at: vec2f, far: f32) -> vec4f {
    let slice = sqrt(min(far / HAZE_END, 1.0)) * HAZE_SLICES;
    let found = textureSampleLevel(volume, between, vec3f(at, (slice - 0.5) / HAZE_SLICES), 0.0);
    // Within the first slice there is less of it the closer things are.
    let part = min(slice * slice, 1.0);
    return vec4f(found.rgb * part, 1.0 - (1.0 - found.a) * part);
}

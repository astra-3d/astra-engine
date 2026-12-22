// Where there are clouds, and how dense they are. Metres.

struct Clouds {
    // The camera in the pattern of the clouds, which the wind moves. The pattern repeats after
    // `PERIOD`.
    origin: vec3f,
    // The camera over the ground.
    altitude: f32,
    bottom: f32,
    thick: f32,
    coverage: f32,
    kind: f32,
    // The light that a metre of the densest cloud takes away.
    density: f32,
    rain: f32,
    ice: f32,
    ice_altitude: f32,
    // Of the smallest steps.
    step: f32,
    steps: u32,
    frame: u32,
    // Pixels of the kept picture along a side of a ray's cell on the screen.
    scale: u32,
    // The light of the clear sky.
    sky: vec3f,
    spread: f32,
    // Which of each 2 x 2 pixels of the kept picture has a ray in this frame.
    offset: vec2u,
    // 0 if nothing can be kept from the last frame.
    is_kept: u32,
    has_map: u32,
    // How the camera and the clouds have moved since the last frame.
    moved: vec3f,
    map_size: f32,
    last_corner: vec3f,
    // The painted map's middle, relative to the camera.
    map_x: f32,
    last_across: vec3f,
    map_z: f32,
    last_down: vec3f,
    // How wide a pixel of the kept picture is, a metre away.
    pixel: f32,
    // The light that the ground sends back up.
    ground: vec3f,
}

const PERIOD = 131072.0;
const SHAPE_PERIOD = 8192.0;
const DETAIL_PERIOD = 1024.0;

@group(1) @binding(0) var<uniform> clouds: Clouds;
@group(1) @binding(1) var repeat_sampler: sampler;
@group(1) @binding(2) var shapes: texture_3d<f32>;
@group(1) @binding(3) var details: texture_3d<f32>;
@group(1) @binding(4) var weathers: texture_2d<f32>;
@group(1) @binding(5) var painted: texture_2d<f32>;

// The part of `v` over `low`, from 0 to 1.
fn over(v: f32, low: f32) -> f32 {
    return saturate((v - low) / max(1.0 - low, 1e-3));
}

// Coverage, kind and rain at a place, relative to the camera. `wide` is how much of the world
// one sample stands for.
fn weather_at(way: vec2f, wide: f32) -> vec3f {
    let level = log2(max(wide, 1.0) * f32(textureDimensions(weathers).x) / PERIOD);
    let noise = textureSampleLevel(weathers, repeat_sampler, (clouds.origin.xz + way) / PERIOD, max(level, 0.0));
    var found = vec3f(
        saturate(clouds.coverage * 2.0 - 1.0 + noise.r),
        saturate(clouds.kind + (noise.g - 0.5) * 0.5),
        saturate(clouds.rain * 2.0 - 1.0 + noise.b),
    );
    if clouds.has_map != 0u {
        let at = (way - vec2f(clouds.map_x, clouds.map_z)) / clouds.map_size + 0.5;
        if all(at > vec2f(0.0)) && all(at < vec2f(1.0)) {
            let paint = textureSampleLevel(painted, smooth_sampler, at, 0.0);
            found = mix(found, paint.rgb, paint.a);
        }
    }
    return found;
}

// How full a cloud may be at a height from 0 to 1. Kind 0 is a flat layer, 0.5 heaps, and 1
// towers with an anvil.
fn profile(h: f32, kind: f32, coverage: f32) -> f32 {
    let layer = smoothstep(0.0, 0.08, h) * (1.0 - smoothstep(0.18, 0.42, h));
    // Where there is more cloud, it also rises higher.
    let top = 0.35 + 0.65 * coverage;
    let heap = smoothstep(0.0, 0.10, h) * (1.0 - smoothstep(top * 0.45, top, h));
    let tower = smoothstep(0.0, 0.06, h) * (1.0 - smoothstep(0.80, 1.0, h));
    return mix(mix(layer, heap, saturate(kind * 2.0)), tower, saturate(kind * 2.0 - 1.0));
}

// The body of a cloud, without small detail. `h` counts from 0 at the bottom to 1.
fn body(way: vec3f, h: f32, weather: vec3f, wide: f32) -> f32 {
    let kind = weather.y;
    // Towers spread at the top.
    let anvil = saturate(kind * 2.0 - 1.0) * smoothstep(0.65, 0.9, h);
    let coverage = pow(weather.x, 1.0 - 0.6 * anvil);
    let full = profile(h, kind, weather.x);
    if full * coverage <= 0.0 {
        return 0.0;
    }
    let place = clouds.origin + vec3f(way.x, h * clouds.thick, way.z);
    let level = log2(max(wide * 128.0 / SHAPE_PERIOD, 1.0));
    let noise = textureSampleLevel(shapes, repeat_sampler, place / SHAPE_PERIOD, level);
    let shape = mix(noise.g * 0.55 + noise.r * 0.45, noise.r, saturate(kind * 2.5));
    return over(shape * full, 1.0 - coverage) * mix(coverage, 1.0, 0.3);
}

// Eats small pieces out of the edge. Below 0 there is no cloud, and the value says how far
// from one the place is.
fn carve(body: f32, way: vec3f, h: f32, kind: f32, wide: f32, away: f32) -> f32 {
    let level = log2(max(wide * 64.0 / DETAIL_PERIOD, 1.0));
    // Far away, only the average is left of it.
    if level > 4.5 {
        return over(body, 0.12);
    }
    let rises = saturate(kind * 2.0);
    let deep = mix(0.25, 0.55, rises);
    // Heads have a hard edge, so little body is enough for a full cloud. But crumbs that hang
    // alone in the air have less body than that, and fade.
    let hard = mix(1.5, 4.5, rises) * smoothstep(0.0, 0.14, body);
    // Nothing that is eaten here can change the middle of a cloud.
    if (body - deep) * hard >= 1.0 - deep {
        return 1.0;
    }
    let straight = clouds.origin + vec3f(way.x, h * clouds.thick, way.z);
    // Turned against the large shapes, so that no grid shows from above. With whole numbers
    // it still repeats after `PERIOD`.
    let place = vec3f(2.0 * straight.x + straight.z, 2.0 * straight.y, 2.0 * straight.z - straight.x) * 0.5;
    let noise = textureSampleLevel(details, repeat_sampler, place / DETAIL_PERIOD, level).rg;
    // Threads at the bottom, round heads further up.
    let heads = saturate(h * 6.0);
    var piece = mix(noise.g * 0.8, 1.0 - noise.r, heads) * deep;
    // Close by, the same once more and smaller, but only where it decides something.
    let near = (1.0 - smoothstep(6000.0, 16000.0, away)) * 0.45 * deep;
    let least = piece - near * 0.5;
    if near > 0.0 && body > least && (body - piece - near * 0.5) * hard < 1.0 {
        let finer_level = log2(max(wide * 64.0 * 4.25 / DETAIL_PERIOD, 1.0)) + 0.5;
        let finer = textureSampleLevel(details, repeat_sampler, place.zxy / DETAIL_PERIOD * 4.25, finer_level).rg - 0.45;
        piece += mix(finer.g * 0.8, -finer.r, heads) * near;
    }
    let left = (body - piece) / max(1.0 - piece, 1e-3);
    return min(left * select(1.0, hard, left > 0.0), 1.0);
}

// From the density between 0 and 1 to the light that is lost per metre.
fn loss(dense: f32, h: f32, rain: f32) -> f32 {
    // Water gathers further up in a cloud.
    return dense * clouds.density * mix(0.45, 1.25, saturate(h * 1.6)) * (1.0 + rain * 0.6);
}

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
    // How much of the sky the high layer has, and where it is.
    high: f32,
    high_altitude: f32,
    // Of the smallest steps.
    step: f32,
    steps: u32,
    frame: u32,
    // How much longer steps in clouds are than for a perfect picture.
    rough: f32,
    // The light of the clear sky.
    sky: vec3f,
    spread: f32,
    // Which pixel of each cell of the kept picture has a ray in this frame.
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
    // Pixels of the kept picture along a side of a cell, which has one ray in each frame.
    cell: u32,
    // Of the high layer: how much of it is small heaps, and how much an even veil. The rest
    // is streaks.
    high_heaps: f32,
    high_veil: f32,
    // The light that it takes where it is densest, straight through.
    high_dense: f32,
    // How often the texture of small heaps repeats within `PERIOD`.
    high_count: f32,
    // The level of the light that is made in this frame, or their number for all.
    level: u32,
    // How much small heaps stand in rows. The others are soft lumps.
    high_rows: f32,
    // Of the kept picture, in pixels.
    kept_size: vec2f,
    // Of how many rays a pixel is the average, if nothing moves.
    patience: f32,
    // Whether the camera goes somewhere or the weather changes, from 0 to 1. Turning does not
    // count.
    travels: f32,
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
@group(1) @binding(6) var sheets: texture_2d<f32>;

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
    // Heaps hang down from the bottom, and light gets in between them.
    let lift = saturate(noise.b * 2.8 - 0.75) * 0.34 * saturate(kind * 2.5);
    return over(shape * full * smoothstep(lift - 0.04, lift + 0.08, h), 1.0 - coverage) * mix(coverage, 1.0, 0.3);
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
    let deep = mix(0.25, 0.42, rises);
    // Heads have a hard edge, so little body is enough for a full cloud. But crumbs that hang
    // alone in the air have less body than that, and fade.
    let hard = mix(1.5, 2.6, rises) * smoothstep(0.0, 0.2, body);
    // Nothing that is eaten here can change the middle of a cloud.
    if (body - deep) * hard >= 1.0 - deep {
        return 1.0;
    }
    let straight = clouds.origin + vec3f(way.x, h * clouds.thick, way.z);
    // Turned against the large shapes, so that no grid shows from above. With whole numbers
    // it still repeats after `PERIOD`.
    let place = vec3f(2.0 * straight.x + straight.z, 2.0 * straight.y, 2.0 * straight.z - straight.x) * 0.5;
    let noise = textureSampleLevel(details, repeat_sampler, place / DETAIL_PERIOD, level).rg;
    // More threads at the bottom, and round heads further up.
    let heads = saturate(h * 6.0 + 0.35);
    var piece = mix(noise.g * 0.8, 1.0 - noise.r, heads) * deep;
    // Close by, the same once more and smaller, but only where it decides something.
    let near = (1.0 - smoothstep(4000.0, 10000.0, away)) * 0.45 * deep;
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

// The high layer. `wide` is how much of the world a sample stands for. Only fine patterns get
// coarser with it. Those that say where something is must not, or it would wander when one
// comes closer.

// How many metres one small heap is wide.
fn heap_size() -> f32 {
    return PERIOD / (clouds.high_count * 16.0);
}

// Bends the rows of heaps. Whole numbers of waves, so that it repeats after `PERIOD`.
fn bent(place: vec2f) -> vec2f {
    let t = place * (2.0 * PI / PERIOD);
    // Gentle, or heaps would be drawn out where rows are bent.
    return place + vec2f(
        900.0 * sin(t.y * 3.0 + 1.0) + 260.0 * sin(t.x * 5.0 + t.y * 7.0),
        1500.0 * sin(t.x * 3.0 + 2.0) + 420.0 * sin(t.x * 8.0 - t.y * 3.0 + 0.5) + 110.0 * sin(t.x * 23.0 + t.y * 6.0),
    );
}

// How full of heaps the sky is around a place, from 0 to 1.
fn heaps_around(place: vec2f, wide: f32) -> f32 {
    // Wide fields that thin out slowly, with open sky between them.
    let level = max(log2(wide * 512.0 / PERIOD), 2.0);
    let field = textureSampleLevel(weathers, repeat_sampler, place / PERIOD, level);
    let part = textureSampleLevel(weathers, repeat_sampler, place.yx * 3.0 / PERIOD, level + 1.0).b;
    return smoothstep(0.0, 1.0, (field.g - 0.5) * 1.5 + (part - 0.5) * mix(1.6, 0.8, clouds.high_rows) + clouds.high * 1.7 - mix(0.5, 0.65, clouds.high_rows));
}

// How thick the heap at a bent place is, from 0 to 1.
fn heap_at(place: vec2f, full: f32, wide: f32, is_fine: bool) -> f32 {
    let counts = vec2f(clouds.high_count, round(clouds.high_count * 1.3));
    let level = max(log2(wide * counts.y * 1024.0 / PERIOD), 0.0);
    let found = textureSampleLevel(sheets, repeat_sampler, place * counts / PERIOD, level);
    let low = mix(mix(0.56, 0.30, full), mix(0.42, 0.16, full), clouds.high_rows);
    var frayed = (found.g - 0.35) * 0.22;
    if is_fine && level < 2.5 {
        // Turned, with whole numbers, so that it is not the same pattern again.
        let turned = vec2f(3.0 * place.x + 2.0 * place.y, 3.0 * place.y - 2.0 * place.x) * clouds.high_count / PERIOD;
        let finer = textureSampleLevel(sheets, repeat_sampler, turned, level + 1.5).g;
        frayed += (finer - 0.5) * 0.16 * (1.0 - level / 2.5);
    }
    let left = mix(found.a, found.r, clouds.high_rows) - frayed - low;
    return saturate(left / (mix(0.92, 0.95, clouds.high_rows) - low)) * smoothstep(0.0, 0.85, full);
}

// Streaks and veils: how dense they are, from 0 to 1.
fn ice_at(place: vec2f, wide: f32) -> f32 {
    let level = max(log2(wide * 512.0 / PERIOD), 0.0);
    let large = textureSampleLevel(weathers, repeat_sampler, place / PERIOD, level);
    // Two sizes of the same streaks, turned a little, so that no pattern repeats.
    let one = vec2f(6.0 * place.x + place.y, 6.0 * place.y - place.x) / PERIOD;
    let two = vec2f(17.0 * place.x + 5.0 * place.y, 17.0 * place.y - 5.0 * place.x) / PERIOD;
    let fine = max(log2(wide * 6.0 * 1024.0 / PERIOD), 0.0);
    let fibres = textureSampleLevel(sheets, repeat_sampler, one, fine).b * 0.62
        + textureSampleLevel(sheets, repeat_sampler, two, fine + 1.5).b * 0.38;
    let around = smoothstep(0.25, 0.85, large.a * 0.6 + large.g * 0.55 + clouds.high * 0.5 - 0.3);
    let streaks = smoothstep(0.75 - around * 0.5, 1.15 - around * 0.35, fibres) * around;
    let veil = clouds.high * (0.45 + 0.55 * smoothstep(0.2, 0.8, large.a * 0.4 + fibres * 0.6));
    return mix(streaks, veil, clouds.high_veil);
}

// All of the high layer over a place in the pattern of the clouds, from 0 to 1.
fn high_at(place: vec2f, wide: f32) -> f32 {
    var dense = 0.0;
    if clouds.high_heaps < 1.0 {
        dense = ice_at(place, wide);
    }
    if clouds.high_heaps > 0.0 {
        let heap = heap_at(bent(place), heaps_around(place, wide), wide, false);
        dense = mix(dense, saturate(heap * 1.4), clouds.high_heaps);
    }
    return dense;
}

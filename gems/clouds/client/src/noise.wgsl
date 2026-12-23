// Makes the textures that clouds are shaped from. Runs once. All of it repeats without a seam.

@group(0) @binding(0) var volume_out: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(1) var map_out: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var volume_in: texture_3d<f32>;
@group(0) @binding(3) var map_in: texture_2d<f32>;

fn hash(place: vec3i, period: i32, seed: u32) -> vec3f {
    let p = vec3u((place % period + period) % period);
    var h = vec3u(p.x + seed * 1013u, p.y + seed * 2027u, p.z + seed * 4051u) * 1664525u + 1013904223u;
    h.x += h.y * h.z;
    h.y += h.z * h.x;
    h.z += h.x * h.y;
    h ^= h >> vec3u(16u);
    h.x += h.y * h.z;
    h.y += h.z * h.x;
    h.z += h.x * h.y;
    return vec3f(h >> vec3u(8u)) / 16777216.0;
}

// From about -1 to 1. `p` counts cells.
fn waves(p: vec3f, period: i32, seed: u32) -> f32 {
    let cell = vec3i(floor(p));
    let at = fract(p);
    let ease = at * at * at * (at * (at * 6.0 - 15.0) + 10.0);
    var corners: array<f32, 8>;
    for (var i = 0; i < 8; i++) {
        let corner = vec3i(i & 1, (i >> 1) & 1, i >> 2);
        let slope = hash(cell + corner, period, seed) * 2.0 - 1.0;
        corners[i] = dot(slope, at - vec3f(corner));
    }
    let x0 = mix(vec2f(corners[0], corners[4]), vec2f(corners[1], corners[5]), ease.x);
    let x1 = mix(vec2f(corners[2], corners[6]), vec2f(corners[3], corners[7]), ease.x);
    let y = mix(x0, x1, ease.y);
    return mix(y.x, y.y, ease.z) * 1.5;
}

// 1 in the middle of round bubbles, and 0 where they meet.
fn bubbles(p: vec3f, period: i32, seed: u32) -> f32 {
    let cell = vec3i(floor(p));
    let at = fract(p);
    var least = 1.0;
    for (var i = 0; i < 27; i++) {
        let next = vec3i(i % 3, (i / 3) % 3, i / 9) - 1;
        let way = vec3f(next) + hash(cell + next, period, seed) - at;
        least = min(least, dot(way, way));
    }
    return 1.0 - sqrt(least);
}

// The part of `v` between `low` and `high`.
fn between(v: f32, low: f32, high: f32) -> f32 {
    return (v - low) / (high - low);
}

fn many_waves(p: vec3f, cells: i32, octaves: i32, seed: u32) -> f32 {
    var sum = 0.0;
    var part = 0.5;
    var count = cells;
    for (var i = 0; i < octaves; i++) {
        sum += waves(p * f32(count), count, seed + u32(i)) * part;
        part *= 0.5;
        count *= 2;
    }
    return sum;
}

fn many_bubbles(p: vec3f, cells: i32, seed: u32) -> f32 {
    return bubbles(p * f32(cells), cells, seed) * 0.625
        + bubbles(p * f32(cells * 2), cells * 2, seed + 1u) * 0.25
        + bubbles(p * f32(cells * 4), cells * 4, seed + 2u) * 0.125;
}

// Red: heaps, for clouds that rise. Green: long soft waves, for flat layers.
@compute @workgroup_size(4, 4, 4)
fn shape(@builtin(global_invocation_id) id: vec3u) {
    let p = (vec3f(id) + 0.5) / vec3f(textureDimensions(volume_out));
    let soft = many_waves(p, 4, 5, 1u) * 0.5 + 0.5;
    let round = many_bubbles(p, 4, 20u);
    // Waves connect the bubbles, and smaller bubbles eat into them.
    let heaps = mix(1.0, soft, 0.9);
    let joined = between(heaps, 1.0 - round, 1.0) * 0.6 + round * 0.55;
    let bend = vec3f(waves(p * 9.0, 9, 31u), waves(p * 9.0, 9, 32u), waves(p * 9.0, 9, 33u));
    let small = many_bubbles(p + bend * 0.03, 10, 40u);
    let red = saturate(between(joined, (1.0 - small) * 0.35, 1.0));
    let green = saturate(many_waves(p, 3, 4, 60u) * 0.9 + 0.5);
    textureStore(volume_out, id, vec4f(red, green, small, 1.0));
}

// Red: small bubbles. Green: thin threads.
@compute @workgroup_size(4, 4, 4)
fn detail(@builtin(global_invocation_id) id: vec3u) {
    let p = (vec3f(id) + 0.5) / vec3f(textureDimensions(volume_out));
    // Bent, or one would see balls.
    let bend = vec3f(waves(p * 5.0, 5, 71u), waves(p * 5.0, 5, 72u), waves(p * 5.0, 5, 73u));
    let red = many_bubbles(p + bend * 0.07, 4, 80u);
    let green = 1.0 - abs(many_waves(p, 5, 3, 90u)) * 2.0;
    textureStore(volume_out, id, vec4f(saturate(vec2f(red, green)), 0.0, 1.0));
}

// Red: where there are clouds. Green: how high they rise. Blue: where it rains. Alpha:
// streaks of ice high up.
@compute @workgroup_size(8, 8)
fn weather(@builtin(global_invocation_id) id: vec3u) {
    let p = vec3f((vec2f(id.xy) + 0.5) / vec2f(textureDimensions(map_out)), 0.37);
    let groups = many_waves(p, 5, 4, 110u);
    // Large and small clouds, and places that have more of the one or of the other.
    let large = many_bubbles(p, 17, 120u) - 0.45;
    let little = many_bubbles(p, 47, 123u) - 0.45;
    let which = smoothstep(-0.25, 0.25, waves(p * 13.0, 13, 126u));
    // More of single clouds than of groups, or half of the sky would be empty.
    let red = 0.6 + groups * 0.45 + mix(large * 1.05 + little * 0.35, large * 0.35 + little * 1.05, which);
    let green = 0.5 + many_waves(p + 0.31, 7, 4, 130u) * 1.1;
    let blue = 0.5 + many_waves(p + 0.77, 6, 3, 140u) * 1.2;
    // Streaks lie along x, and larger waves bend them.
    let bend = vec3f(waves(p * 6.0, 6, 150u), waves(p * 6.0, 6, 151u), 0.0) * 0.035;
    let q = p + bend;
    let streaks = many_waves(vec3f(q.xy, 0.2), 8, 2, 152u);
    var fine = 0.0;
    var part = 0.5;
    for (var i = 0; i < 4; i++) {
        let across = f32(24 << u32(i));
        // Periods have to divide both sides, so the long side has its own number of cells.
        fine += wave_streak(q.xy, vec2f(across * 0.25, across), 160u + u32(i)) * part;
        part *= 0.55;
    }
    let alpha = saturate(0.35 + streaks * 0.9 + fine * 0.55);
    textureStore(map_out, id.xy, vec4f(saturate(vec3f(red, green, blue)), alpha));
}

// Heaps that stand in rows along x, as waves in the air make them. Each is a little out of
// place and has its own size. 1 in their middle. `count` is even.
fn rows(p: vec2f, count: i32, seed: u32) -> f32 {
    let cell = vec2i(floor(p));
    var sum = 0.0;
    for (var i = 0; i < 20; i++) {
        let next = cell + vec2i(i % 5 - 2, i / 5 - 1);
        let own = hash(vec3i(next, 0), count, seed);
        // Every second row is moved by half a heap.
        let odd = f32(((next.y % 2) + 2) % 2) * 0.5;
        let middle = vec2f(next) + vec2f(0.5 + odd - 0.25, 0.5) + (own.xy - 0.5) * vec2f(0.8, 0.6);
        var way = (p - middle) / mix(0.65, 1.15, own.z);
        // Like the crest of a wave: steep in front, and thinning out behind.
        way *= vec2f(0.95 + 0.2 * way.y, select(0.62, 2.0, way.y > 0.0));
        let part = saturate(1.0 - dot(way, way));
        // Neighbours grow together softly.
        let height = 0.55 + 0.45 * fract(own.z * 7.0 + own.x * 3.0);
        sum += pow(part * part * height, 3.0);
    }
    // Close to the highest one, so that crests stay apart where they meet.
    return pow(sum, 1.0 / 3.0);
}

// What the high layer is made of. Red: heaps, 16 along a side. Green: what frays them. Blue:
// fine streaks along x. Alpha: soft lumps without any order, that run into each other.
@compute @workgroup_size(8, 8)
fn sheet(@builtin(global_invocation_id) id: vec3u) {
    let p = vec3f((vec2f(id.xy) + 0.5) / vec2f(textureDimensions(map_out)), 0.43);
    let bend = vec3f(waves(p * 24.0, 24, 171u), waves(p * 24.0, 24, 172u), 0.0);
    let ruffled = vec3f(waves(p * 53.0, 53, 177u), waves(p * 53.0, 53, 178u), 0.0);
    let q = p + bend * 0.02 + ruffled * 0.007;
    let head = rows(q.xy * 16.0, 16, 173u);
    let small = bubbles(vec3f(q.xy * 43.0, 0.5), 43, 174u) * 0.6 + bubbles(vec3f(q.xy * 97.0, 0.5), 97, 175u) * 0.4;
    let soft = many_waves(p, 11, 5, 176u) + 0.5;
    let red = saturate(head) * 0.68 + small * 0.12 + soft * 0.20;
    let green = many_waves(p + bend * 0.01, 37, 4, 180u) * 0.9 + 0.5;
    let wide = vec3f(waves(p * 5.0, 5, 185u), waves(p * 5.0, 5, 186u), 0.0) * 0.05
        + vec3f(waves(p * 13.0, 13, 187u), waves(p * 13.0, 13, 188u), 0.0) * 0.012;
    let r = p + wide;
    var blue = 0.0;
    var part = 0.5;
    for (var i = 0; i < 5; i++) {
        let across = f32(20 << u32(i));
        blue += wave_streak(r.xy, vec2f(across * 0.2, across), 190u + u32(i)) * part;
        part *= 0.62;
    }
    let blown = p + bend * 0.03 + ruffled * 0.012;
    let lumps = bubbles(vec3f(blown.xy * 15.0, 0.5), 15, 201u) * 0.6 + bubbles(vec3f(blown.xy * 34.0, 0.5), 34, 202u) * 0.4;
    let groups = many_waves(p + bend * 0.02, 6, 5, 203u) * 0.9 + 0.5;
    let alpha = lumps * 0.55 + groups * 0.45;
    textureStore(map_out, id.xy, saturate(vec4f(red, green, blue * 0.62 + 0.5, alpha)));
}

// Waves with other numbers of cells along x and y.
fn wave_streak(p: vec2f, cells: vec2f, seed: u32) -> f32 {
    let q = p * cells;
    let cell = vec2i(floor(q));
    let at = fract(q);
    let ease = at * at * (3.0 - 2.0 * at);
    let size = vec2i(cells);
    var corners: array<f32, 4>;
    for (var i = 0; i < 4; i++) {
        let corner = cell + vec2i(i & 1, i >> 1);
        let wrapped = (corner % size + size) % size;
        corners[i] = hash(vec3i(wrapped, 0), 4096, seed).x * 2.0 - 1.0;
    }
    return mix(mix(corners[0], corners[1], ease.x), mix(corners[2], corners[3], ease.x), ease.y);
}

// The next smaller version of a texture.
@compute @workgroup_size(4, 4, 4)
fn shrink_volume(@builtin(global_invocation_id) id: vec3u) {
    var sum = vec4f(0.0);
    for (var i = 0u; i < 8u; i++) {
        sum += textureLoad(volume_in, id * 2u + vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u), 0);
    }
    textureStore(volume_out, id, sum / 8.0);
}

@compute @workgroup_size(8, 8)
fn shrink_map(@builtin(global_invocation_id) id: vec3u) {
    var sum = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        sum += textureLoad(map_in, id.xy * 2u + vec2u(i & 1u, i >> 1u), 0);
    }
    textureStore(map_out, id.xy, sum / 4.0);
}

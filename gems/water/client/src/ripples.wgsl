// Computes the slopes of waves shorter than 8 m for a square, which repeats. There are two of
// them, each with its own waves: one for those down to 0.4 m, and one for what is left.
//
// The wind gives each wave its height. Every frame gives it its turn, and a Fourier transform adds them all
// up: first along the rows, then along the columns. One complex number holds both slopes, and
// another one how far the water moves to the side. It moves towards the crests, which makes them
// sharp and the troughs flat, so in the end each place looks for the water that has come there.
// `sea.rs` in the shared crate explains the formulas of the wind.

struct Ripples {
    // The direction of the wind, and what `Spectrum` has.
    wind: vec2f,
    peak: f32,
    strength: f32,
    moment: u32,
    // How many metres the square is wide.
    wide: f32,
    // Longer waves are elsewhere.
    longest: f32,
    // The picture has no room for shorter ones. They fade out up to there.
    shortest: f32,
    // How much more energy the shortest waves have than the formula for long ones gives them.
    more: f32,
    unused: vec3f,
}

const SIZE = 256u;
const GRAVITY = 9.81;
const TURN = 6.28318531;
const PI = 3.14159265;
// The shortest waves in the larger square. The smaller one goes on where they fade out.
const HANDED_OVER = 0.28;
// Waves shorter than this get more energy, and those shorter than `HANDED_OVER` all of it.
const LIVELY = 4.0;
// What the skin of the water does to small waves, in cubic metres per square second.
const SKIN = 7.4e-5;
// Turns in 3276.8 seconds are whole numbers, as for longer waves.
const LOOP = 3276.8;

@group(0) @binding(0) var<uniform> ripples: Ripples;
// Two numbers for each wave from a bell curve.
@group(0) @binding(1) var<storage, read> chance: array<vec2f>;
@group(0) @binding(2) var<storage, read_write> between: array<vec4f>;
@group(0) @binding(3) var slopes: texture_storage_2d<rgba16float, write>;
// The slopes of the two waves of each place before they turn, one after the other.
@group(0) @binding(4) var<storage, read_write> waves: array<vec4f>;

var<workgroup> line: array<vec4f, 256>;

fn times(a: vec2f, b: vec2f) -> vec2f {
    return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// The same for two pairs of numbers.
fn both_times(a: vec4f, b: vec2f) -> vec4f {
    return vec4f(times(a.xy, b), times(a.zw, b));
}

// How often a wave fits into the square, from its place in the transform.
fn signed(place: vec2u) -> vec2f {
    return vec2f((vec2i(place) + 128) % 256 - 128);
}

// The mean square of the heights of all waves with this number of times, without direction.
fn energy(number: f32, frequency: f32) -> f32 {
    let ratio = frequency / ripples.peak;
    let width = select(0.09, 0.07, ratio <= 1.0);
    let top = pow(3.3, exp(-(ratio - 1.0) * (ratio - 1.0) / (2.0 * width * width)));
    let square = ratio * ratio;
    let per_frequency = ripples.strength * GRAVITY * GRAVITY / pow(frequency, 5.0)
        * exp(-1.25 / (square * square)) * top;
    let step = TURN / ripples.wide;
    return per_frequency * GRAVITY / (2.0 * frequency) / number * step * step;
}

// How narrow the directions are around the wind.
fn narrow(frequency: f32) -> f32 {
    let ratio = max(frequency / ripples.peak, 0.01);
    if ratio < 0.95 {
        return 2.61 * pow(ratio, 1.3);
    }
    if ratio < 1.6 {
        return 2.28 * pow(ratio, -1.3);
    }
    return pow(10.0, -0.4 + 0.8393 * exp(-0.567 * 2.0 * log(ratio)));
}

// The part of the waves that goes into a direction, per radian.
fn share(narrow: f32, direction: vec2f) -> f32 {
    let along = dot(direction, ripples.wind);
    let across = direction.y * ripples.wind.x - direction.x * ripples.wind.y;
    let far = 1.0 / cosh(narrow * atan2(across, along));
    return narrow / (2.0 * tanh(narrow * PI)) * far * far;
}

// How often a wave turns in the time that all repeat after.
fn turns_of(size: f32) -> u32 {
    let number = TURN / size;
    return u32(round(sqrt(GRAVITY * number + SKIN * number * number * number) * LOOP / TURN));
}

// What does not change until the wind does. The slope along the wind is the real part, and that
// across it the imaginary one.
@compute @workgroup_size(8, 8)
fn follow_wind(@builtin(global_invocation_id) id: vec3u) {
    let place = id.xy;
    let index = place.y * SIZE + place.x;
    let often = signed(place);
    let far = length(often);
    let size = ripples.wide / max(far, 0.001);
    if size > ripples.longest || size < ripples.shortest {
        waves[index] = vec4f(0.0);
        return;
    }
    let number = TURN / size;
    let frequency = sqrt(GRAVITY * number);
    let direction = often / far;
    let close = narrow(frequency);
    var part = smoothstep(ripples.shortest, ripples.shortest * 2.0, size);
    if ripples.longest < 1.0 {
        // Together, both squares have all of the energy.
        let theirs = smoothstep(HANDED_OVER, HANDED_OVER * 2.0, size);
        part *= sqrt(1.0 - theirs * theirs);
    }
    // Half for each of the two waves, and half for each of the two numbers.
    let lively = 1.0 + ripples.more * smoothstep(0.0, 1.0, log(LIVELY / size) / log(LIVELY / HANDED_OVER));
    let high = sqrt(energy(number, frequency) * lively * 0.25) * part;
    let there = (vec2u(SIZE) - place) % SIZE;
    let mine = chance[index] * sqrt(share(close, direction));
    let other = chance[there.y * SIZE + there.x] * sqrt(share(close, -direction));
    let along = dot(direction, ripples.wind) * number;
    let across = (direction.y * ripples.wind.x - direction.x * ripples.wind.y) * number;
    let slope = high * vec2f(-across, along);
    waves[index] = vec4f(times(mine, slope), times(vec2f(other.x, -other.y), slope));
}

// Both slopes of a wave now, and how far it moves the water to the side.
fn wave_now(place: vec2u) -> vec4f {
    let far = length(signed(place));
    if far * ripples.longest < ripples.wide || far * ripples.shortest > ripples.wide {
        return vec4f(0.0);
    }
    let turns = turns_of(ripples.wide / far) * ripples.moment;
    let angle = f32(turns >> 8u) / 16777216.0 * TURN;
    let turned = vec2f(cos(angle), -sin(angle));
    let both = waves[place.y * SIZE + place.x];
    let slope = times(both.xy, turned) + times(both.zw, vec2f(turned.x, -turned.y));
    // The water moves as far as it is steep, divided by the number of the wave.
    return vec4f(slope, slope * ripples.wide / (TURN * far));
}

// The order in which the transform wants its input: the four pairs of bits turned around.
fn turned_around(i: u32) -> u32 {
    return ((i & 3u) << 6u) | ((i & 12u) << 2u) | ((i & 48u) >> 2u) | (i >> 6u);
}

// One of 64 butterflies of a step. Each joins four numbers.
fn butterfly(i: u32, quarter: u32) {
    let j = i % quarter;
    let first = (i / quarter) * quarter * 4u + j;
    let angle = TURN * f32(j) / f32(quarter * 4u);
    let w = vec2f(cos(angle), sin(angle));
    let w2 = times(w, w);
    let a = line[first];
    let b = both_times(line[first + quarter], w);
    let c = both_times(line[first + 2u * quarter], w2);
    let d = both_times(line[first + 3u * quarter], times(w2, w));
    let even = a + c;
    let odd = a - c;
    let sum = b + d;
    let other = b - d;
    let side = vec4f(-other.y, other.x, -other.w, other.z);
    line[first] = even + sum;
    line[first + quarter] = odd + side;
    line[first + 2u * quarter] = even - sum;
    line[first + 3u * quarter] = odd - side;
}

@compute @workgroup_size(64)
fn rows(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) group: vec3u) {
    for (var n = 0u; n < 4u; n++) {
        let x = i * 4u + n;
        line[turned_around(x)] = wave_now(vec2u(x, group.x));
    }
    for (var quarter = 1u; quarter < SIZE; quarter *= 4u) {
        workgroupBarrier();
        butterfly(i, quarter);
    }
    workgroupBarrier();
    for (var n = 0u; n < 4u; n++) {
        let x = i * 4u + n;
        between[group.x * SIZE + x] = line[x];
    }
}

@compute @workgroup_size(64)
fn columns(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) group: vec3u) {
    for (var n = 0u; n < 4u; n++) {
        let y = i * 4u + n;
        line[turned_around(y)] = between[y * SIZE + group.x];
    }
    for (var quarter = 1u; quarter < SIZE; quarter *= 4u) {
        workgroupBarrier();
        butterfly(i, quarter);
    }
    workgroupBarrier();
    for (var n = 0u; n < 4u; n++) {
        let y = i * 4u + n;
        // No other column needs these.
        between[y * SIZE + group.x] = line[y];
    }
}

fn found_at(place: vec2i) -> vec4f {
    let at = vec2u(place & vec2i(255));
    return between[at.y * SIZE + at.x];
}

// Between four texels.
fn found_near(place: vec2f) -> vec4f {
    let corner = floor(place);
    let part = place - corner;
    let at = vec2i(corner);
    return mix(
        mix(found_at(at), found_at(at + vec2i(1, 0)), part.x),
        mix(found_at(at + vec2i(0, 1)), found_at(at + vec2i(1, 1)), part.x),
        part.y,
    );
}

// A curve through four values, which keeps small waves as steep as they are.
fn curve(part: f32) -> vec4f {
    let two = part * part;
    let three = two * part;
    return 0.5 * vec4f(
        -three + 2.0 * two - part,
        3.0 * three - 5.0 * two + 2.0,
        -3.0 * three + 4.0 * two + part,
        three - two,
    );
}

// Along the directions of the picture, from those of the wind.
fn turned_back(along: vec2f) -> vec2f {
    return ripples.wind * along.x + vec2f(-ripples.wind.y, ripples.wind.x) * along.y;
}

@compute @workgroup_size(8, 8)
fn sharpen(@builtin(global_invocation_id) id: vec3u) {
    let here = vec2f(id.xy);
    let texels = f32(SIZE) / ripples.wide;
    // The water that is here now was elsewhere.
    var from_there = here;
    for (var i = 0; i < 3; i++) {
        from_there = here - turned_back(found_near(from_there).zw) * texels;
    }
    // How much it was pushed together.
    let x = turned_back(found_near(from_there + vec2f(1.0, 0.0)).zw - found_near(from_there - vec2f(1.0, 0.0)).zw);
    let z = turned_back(found_near(from_there + vec2f(0.0, 1.0)).zw - found_near(from_there - vec2f(0.0, 1.0)).zw);
    let pushed_x = 1.0 + 0.5 * texels * x.x;
    let pushed_z = 1.0 + 0.5 * texels * z.y;
    let mixed = 0.25 * texels * (x.y + z.x);
    let area = max(pushed_x * pushed_z - mixed * mixed, 0.35);

    let corner = floor(from_there);
    let across = curve(from_there.x - corner.x);
    let down = curve(from_there.y - corner.y);
    var slope = vec2f(0.0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            slope += found_at(vec2i(corner) + vec2i(i, j) - 1).xy * across[i] * down[j];
        }
    }
    // Water that is pushed together is steeper.
    let level = turned_back(slope);
    let steep = vec2f(pushed_z * level.x - mixed * level.y, pushed_x * level.y - mixed * level.x) / area;
    let along = vec2f(dot(steep, ripples.wind), steep.y * ripples.wind.x - steep.x * ripples.wind.y);
    textureStore(slopes, id.xy, vec4f(along, along * along));
}

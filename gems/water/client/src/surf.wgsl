// Waves that run to the shore, break, and run up the beach. Needs `layout.wgsl` and
// `shallow.wgsl`.
//
// `surf.rs` in the shared crate does the same and explains it, and a test compares both. A wave
// is a formula of the moment and the place: nothing is stored, and nothing is simulated.

// The seconds between two waves on average. After 400 of them, time begins again.
const BEAT = 8.192;
// How far waves that arrive can still be ahead of the last one, and how many are asked for. The
// oldest one only leaves foam and wet sand behind.
const FRONTS = 4;
// As in the shared crate.
const EARLY = 0.25;
const PILED = 0.3;

// What a wave needs to know of a place. As `Coast` in the shared crate.
struct Coast {
    depth: f32,
    time: f32,
    towards: vec2f,
}

// A wave as it is at a place.
struct Front {
    // Seconds since its crest has passed, and since it was at the shore from here.
    age: f32,
    landed: f32,
    height: f32,
    // How long its front and its back are, in metres.
    before: f32,
    behind: f32,
    // The part of it that has broken, and how far its crest leans forwards, in metres.
    broken: f32,
    lean: f32,
    // How high up the beach it runs, and the seconds that it needs.
    climbs: f32,
    up: f32,
}

// How the water stands over the ground at a place.
struct Lifted {
    // Above the water at rest.
    height: f32,
    // Towards the shore.
    aside: f32,
    // How much of this place is in the thin water that runs up the beach.
    sheet: f32,
}

// Numbers from 0 to 1 that look random, for a wave.
fn chance_of(wave: u32, kind: u32) -> f32 {
    var x = (wave + 1u) * 0x9E3779B9u + kind * 0x7F4A7C15u;
    x = (x ^ (x >> 16u)) * 0x85EBCA6Bu;
    x = (x ^ (x >> 13u)) * 0xC2B2AE35u;
    x = x ^ (x >> 16u);
    return f32(x >> 8u) / 16777216.0;
}

// The speed of a wave, as the bed has it.
fn surf_speed(depth: f32) -> f32 {
    return sqrt(9.81 * (max(depth, 0.0) + 0.5));
}

// The larger of two numbers, without a corner. Then the part of the first one.
fn larger(a: f32, b: f32, soft: f32) -> vec2f {
    let part = saturate(0.5 + 0.5 * (a - b) / soft);
    return vec2f(mix(b, a, part) + soft * part * (1.0 - part), part);
}

// The seconds to the shore. On the beach, water runs up by another rule, so there it is 0.
fn still_to_go(coast: Coast) -> f32 {
    return larger(coast.time, 0.0, 1.0).x;
}

fn sine(sector: vec2f, x: f32, z: f32, turn: f32) -> f32 {
    return sin(sector.x * x + sector.y * z + turn * TURN);
}

// What the number of a wave decides at a place. All of this changes slowly along the shore, so it
// is worked out for the points of the grid only.
struct Bends {
    // How many seconds the wave is early, and how high it is, as a part of `water.surf`.
    late: f32,
    size: f32,
    // How much higher white water is here, and how much further up the beach it runs.
    lumps: f32,
    climbs: f32,
}

// `place` is in the sector.
fn bends_of(place: vec2f, number: f32) -> Bends {
    let wave = u32(number + 800.0) % 400u;
    let sector = place * (TURN / 1024.0);
    let a = chance_of(wave, 0u);
    let b = chance_of(wave, 1u);
    let c = chance_of(wave, 2u);
    let d = chance_of(wave, 3u);
    var bends: Bends;
    // No wave is straight, and none comes when it should.
    bends.late = 0.50 * sine(sector, 5.0, 3.0, a) + 0.34 * sine(sector, -4.0, 9.0, b)
        + 0.17 * sine(sector, 17.0, -11.0, c) + 0.09 * sine(sector, -23.0, -29.0, d)
        + 0.045 * sine(sector, 71.0, -67.0, b + c) + (c - 0.5) * 2.2;
    // Seven or so waves make a set, and along each of them it is not equally high.
    let ends = 0.36 * sine(sector, 7.0, -4.0, d) + 0.30 * sine(sector, 6.0, 11.0, a + b)
        + 0.20 * sine(sector, -19.0, 13.0, c);
    let row = 1.0 + 0.3 * sin(f32(wave) * 57.0 / 400.0 * TURN);
    bends.size = row * (0.62 + 0.55 * a) * (1.0 + ends);
    // White water is lumpy.
    bends.lumps = 0.12 * sine(sector, 71.0, -67.0, a + d) + 0.13 * sine(sector, -103.0, -89.0, c + d)
        + 0.09 * sine(sector, 151.0, 197.0, b);
    bends.climbs = 0.2 * sine(sector, 41.0, 23.0, a) + 0.12 * sine(sector, -67.0, 61.0, d);
    return bends;
}

// What a wave is at a place at all times: how many seconds it is early, its height, that height as
// a part of the one that it breaks at, and how high up the beach it runs. Nothing can be shown that
// is shorter than `apart`.
fn traits_of(bends: Bends, shoal: Shoal, apart: f32) -> vec4f {
    let size = water.surf * bends.size * shoal.sent;
    let swell = size * shoal.grown;
    // A wave breaks when it is nearly as high as the water is deep, and then gets lower with it.
    let full = swell / (0.78 * shoal.depth);
    let square = full * full;
    let lumps = smoothstep(0.8, 1.35, full) * bends.lumps * (1.0 - smoothstep(1.2, 3.0, apart));
    return vec4f(
        bends.late,
        swell / sqrt(sqrt(1.0 + square * square)) * (1.0 + lumps),
        min(full, 3.0),
        min(0.04 + 0.5 * size, 1.4) * shoal.near * (1.0 + bends.climbs),
    );
}

// The depth with the water that piles up at the shore.
fn piled_depth(coast: Coast) -> f32 {
    return max(coast.depth + PILED * water.surf, 0.01);
}

// The wave with a number and these traits, now.
// `ground` is how high the beach is over the water at rest.
fn front_of(traits: vec4f, number: f32, to_go: f32, speed: f32, depth: f32, ground: f32, apart: f32) -> Front {
    var front: Front;
    front.landed = (water.time / BEAT - number) * BEAT + traits.x + EARLY;
    front.climbs = traits.w;
    front.up = 2.5 + 1.7 * sqrt(max(front.climbs, 0.0));
    // On the beach the wave goes on, and is later the higher a place is.
    let higher = min(max(ground, 0.0) / max(front.climbs, 0.05), 1.0);
    front.age = front.landed - EARLY + to_go - 0.5 * front.up * higher;
    front.height = traits.y;
    let full = traits.z;
    front.broken = smoothstep(0.8, 1.35, full);
    let tips = smoothstep(0.5, 1.0, full) * (1.0 - 0.6 * smoothstep(1.1, 1.8, full));
    // A single wave in shallow water is this long.
    let long = min(depth * sqrt(4.0 * depth / (3.0 * max(front.height, 0.01))) * 1.2, speed * 1.5);
    // At the edge of the water the grid needs more points for a front, or the edge gets teeth.
    front.before = max(mix(long * (1.0 - 0.4 * tips), front.height * 0.9 + 0.2, front.broken), mix(3.2, 1.3, smoothstep(0.0, 0.8, -ground)) * apart);
    front.behind = max(mix(long, speed * 1.5, front.broken), 1.3 * apart);
    // Where there is hardly any water, a crest has nothing to fall into.
    // With more it would fold over far, and the grid would show the fold as teeth.
    front.lean = min(tips * front.height * 0.9, 0.6 * front.before) * smoothstep(0.0, 0.8, -ground);
    return front;
}

// What all waves have in common at a place.
struct Shoal {
    to_go: f32,
    speed: f32,
    // See `piled_depth`.
    depth: f32,
    near: f32,
    // What part of the waves comes here, and how much they grow on the way.
    sent: f32,
    grown: f32,
}

fn shoal_at(coast: Coast) -> Shoal {
    var out: Shoal;
    out.to_go = still_to_go(coast);
    out.speed = surf_speed(coast.depth);
    out.depth = piled_depth(coast);
    out.near = min(length(coast.towards), 1.0);
    let with_wind = dot(coast.towards, water.wind) / max(out.near, 1e-3);
    out.sent = (0.8 + 0.2 * with_wind) * out.near;
    // The long waves of the open sea get lost over the same depths, so these take their place.
    let held_there = held(water.surf_number, coast.depth, 1e6);
    let piled = clamp(sqrt(sqrt(2.5 * water.surf / out.depth)), 0.8, 1.4);
    out.grown = sqrt(max(1.0 - held_there * held_there, 0.0)) * piled;
    return out;
}

// The part of the height of a wave, for the metres since its crest has passed.
fn shape_of(front: Front, since: f32) -> f32 {
    let x = since / select(front.behind, front.before, since < 0.0);
    let y = 1.0 / (1.0 + x * x);
    // White water is a step with a long slope behind it, and not a hill.
    return y * mix(y, select(sqrt(y), y, since < 0.0), front.broken);
}

// How high one wave lifts the water, and how far it moves it to the shore.
fn lift_of(front: Front, speed: f32, since: f32) -> vec2f {
    // Others take over before it is this old.
    let age = since / speed;
    let kept = smoothstep(-5.8, -4.4, age) * (1.0 - smoothstep(9.5, 13.5, age));
    let shape = shape_of(front, since) * kept;
    // Without this, waves would add water to the sea.
    let mean = (front.before + front.behind) * 0.78 / (speed * BEAT) * (1.0 - 0.8 * front.broken);
    return vec2f(front.height * (shape - mean * kept), front.lean * shape * shape);
}

// How high up the beach the water of a wave reaches now.
fn climbed(front: Front) -> f32 {
    if front.landed <= 0.0 {
        return -9.0;
    }
    let way = (front.landed - front.up) / select(front.up * 1.45, front.up, front.landed < front.up);
    return front.climbs * (1.0 - way * way);
}

// How thick the water is that a wave has sent up the beach, `inside` metres lower than its
// edge. Outside it is negative.
fn sheet_of(front: Front, inside: f32) -> f32 {
    if inside <= 0.0 {
        return inside;
    }
    // It comes as thick as the wave was at the water's edge, and gets thinner on the way.
    let gone = max(front.landed - front.up, 0.0) / 3.0;
    let kept = (1.0 - 0.75 * smoothstep(0.0, 1.0, front.landed / front.up)) / (1.0 + gone * gone);
    let thick = front.climbs * 0.42 * kept * smoothstep(0.0, 0.5, front.landed) + 0.012;
    // Its edge is round and steep, and not a wedge.
    return thick * inside / (inside + 0.12 * front.climbs + 0.01);
}

// The water at a place, for the metres that each wave is further than it is. `sea` is how high
// other waves lift it.
fn lift(coast: Coast, all: ptr<function, array<Front, FRONTS>>, sea: f32, further: f32) -> Lifted {
    let speed = surf_speed(coast.depth);
    var out = Lifted(sea, 0.0, 0.0);
    for (var i = 0; i < FRONTS - 1; i++) {
        let by = lift_of(all[i], speed, all[i].age * speed + further);
        out.height += by.x;
        out.aside += by.y;
    }
    if coast.depth < 0.5 {
        var sheet = -9.0;
        for (var i = 0; i < FRONTS - 1; i++) {
            sheet = max(sheet, sheet_of(all[i], climbed(all[i]) + coast.depth));
        }
        let both = larger(sheet - coast.depth, out.height, 0.03);
        out.height = both.x;
        out.sheet = both.y;
    }
    return out;
}

// What waves leave behind: the part of the water without foam, and that without bubbles. Then how
// far the pattern of the foam has come towards the shore, in metres.
fn remains_of(coast: Coast, all: ptr<function, array<Front, FRONTS>>) -> vec3f {
    var out = vec3f(1.0, 1.0, 0.0);
    let on_beach = 1.0 - smoothstep(0.0, 0.9, coast.depth);
    for (var i = 0; i < FRONTS; i++) {
        let front = all[i];
        let old = max(front.age, 0.0);
        let passed = front.broken * smoothstep(-0.3, 0.5, front.age) * (1.0 - smoothstep(9.5, 13.5, front.age));
        out.x *= 1.0 - 0.62 * passed / (1.0 + old * old * 0.05);
        out.y *= 1.0 - 0.75 * passed / (1.0 + old * old * 0.02);
        // Water goes along with the front, and slowly back.
        let ebb = 1.0 - smoothstep(1.0, 9.0, front.age);
        out.z += front.height * (0.5 + 1.3 * front.broken) * smoothstep(-0.8, 1.6, front.age) * ebb * (1.0 - on_beach);
        if on_beach > 0.0 && front.landed > 0.0 {
            out.z += max(climbed(front), 0.0) * 14.0 * on_beach * (1.0 - smoothstep(5.0, 9.0, front.landed));
            let lace = saturate(front.climbs * 5.0) * smoothstep(0.0, 0.3, front.landed) * (1.0 - smoothstep(13.0, 16.0, front.landed));
            out.x *= 1.0 - lace * 0.75 * on_beach / (1.0 + front.landed * front.landed * 0.08);
        }
    }
    return out;
}

// Whether waves run to the shore here.
fn has_surf(coast: Coast) -> bool {
    return dot(coast.towards, coast.towards) > 1e-4 && coast.depth < 60.0 && coast.depth > -2.5;
}

// The number of the last wave whose time has come, before bends and delays.
fn last_wave(coast: Coast) -> f32 {
    return floor((water.time + still_to_go(coast)) / BEAT);
}

fn fronts_at(coast: Coast, place: vec2f, apart: f32) -> array<Front, FRONTS> {
    let last = last_wave(coast);
    let shoal = shoal_at(coast);
    var fronts: array<Front, FRONTS>;
    // The one that comes, the last one, and those before.
    for (var i = 0; i < FRONTS; i++) {
        let number = last + 1.0 - f32(i);
        let traits = traits_of(bends_of(place, number), shoal, apart);
        fronts[i] = front_of(traits, number, shoal.to_go, shoal.speed, shoal.depth, -coast.depth, apart);
    }
    return fronts;
}

// Points of the grid keep the traits of each wave in the same slot as their neighbours do, so that
// pixels can mix them. A slot gets another wave where that one is too old or too young to be seen.
fn slot_of(number: f32) -> u32 {
    return u32(number + 800.0) % 4u;
}

const MOST_TRAITS = vec4f(4.0, 8.0, 4.0, 2.0);

fn packed_traits(traits: vec4f) -> vec2u {
    let parts = traits / MOST_TRAITS;
    return vec2u(pack2x16snorm(parts.xy), pack2x16snorm(parts.zw));
}

fn unpacked_traits(packed: vec2u) -> vec4f {
    return vec4f(unpack2x16snorm(packed.x), unpack2x16snorm(packed.y)) * MOST_TRAITS;
}

// How much the light of a front is worked out for each pixel. Farther out, waves are so long
// that the points of the grid are enough.
fn close_look(depth: f32) -> f32 {
    return 1.0 - smoothstep(3.0, 4.5, depth / (water.surf + 0.1));
}

// How the water goes up towards the shore, for places and not for water at rest.
fn surf_slope(coast: Coast, all: ptr<function, array<Front, FRONTS>>, apart: f32) -> f32 {
    let here = lift(coast, all, 0.0, 0.5 * apart);
    let there = lift(coast, all, 0.0, -0.5 * apart);
    // On the beach, the ground is under it and part of the slope of the points.
    let way = max(apart + there.aside - here.aside, 0.25 * apart);
    return (there.height - here.height) / way;
}

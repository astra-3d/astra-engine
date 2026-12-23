// Water that really flows, on two squares around the camera. Needs `layout.wgsl`, `shallow.wgsl`,
// `surf.wgsl`, `bed.wgsl` and `wash_seen.wgsl`.
//
// The water is a depth and a velocity for each cell of a grid that stands still in the world. A
// step is that of Stelling and Duinmeijer, "A staggered conservative scheme for every Froude
// number in rapidly varied shallow water flows" (2003): velocities belong to the sides of cells,
// momentum is conserved where water piles up, and a cell can be dry. So waves get steep and
// break, run up the beach until gravity stops them, drain through the channels in the sand and
// slow down the next wave.
//
// The waves of `surf.wgsl` come in where it is deep, and at the border of the wide square. The small
// one, which has smaller cells, begins and ends with the water of the wide one. So it can move with
// the camera, and nobody sees where it ends. `wash.rs` runs this.

struct Wash {
    // The lowest cell, counted from the middle of the sector of the camera.
    first: vec2i,
    // The cells to fill, for `fill` only.
    corner: vec2i,
    // Seconds: of a step, and since the last frame.
    step: f32,
    frame: f32,
    // Whether each of the two patterns on the water begins again.
    again: vec2u,
    // What floats: its place along x and z in the sector of the camera, and how far it reaches.
    // The first one that reaches nowhere is the end.
    ships: array<vec4f, SHIPS>,
    // Counts frames.
    count: u32,
}

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var<uniform> wash: Wash;
@group(0) @binding(2) var<storage, read> bottom: Bottom;
@group(0) @binding(3) var bed: texture_2d_array<u32>;
// The depth of the water, its velocity through the side towards more x and the one towards more
// z, and the height of the ground over the level that the bed was made for.
@group(0) @binding(4) var state: texture_2d<f32>;
@group(0) @binding(5) var next_state: texture_storage_2d<rgba32float, write>;
// Foam that is new and foam that is left, bubbles in the water, and how wet the sand is.
@group(0) @binding(6) var foam: texture_2d<f32>;
@group(0) @binding(7) var next_foam: texture_storage_2d<rgba16float, write>;
// How far the water has carried each of two patterns.
@group(0) @binding(8) var drift: texture_2d<f32>;
@group(0) @binding(9) var next_drift: texture_storage_2d<rgba16float, write>;
// What `wash_seen.wgsl` reads.
@group(0) @binding(10) var surface: texture_storage_2d<rgba16float, write>;
@group(0) @binding(11) var bends: texture_storage_2d<rgba16float, write>;
@group(0) @binding(12) var smooth_sampler: sampler;
// Where water has hit water or a wall in the last seconds. New ones take the place of the oldest.
@group(0) @binding(13) var<storage, read_write> splashes: Splashes;
// Those of them that still have drops in the air, for `spray.wgsl`.
@group(0) @binding(14) var<storage, read_write> spray: Impacts;
// The wide square, for the small one: what is seen of it, its foam and its ways.
@group(0) @binding(15) var outer_surface: texture_2d_array<f32>;
@group(0) @binding(16) var outer_foam: texture_2d<f32>;
@group(0) @binding(17) var outer_drift: texture_2d<f32>;

struct Splash {
    // In the sector of the camera, and over the water at rest.
    place: vec2f,
    height: f32,
    born: f32,
    towards: vec2f,
    power: u32,
    seed: u32,
}

struct Splashes {
    next: atomic<u32>,
    padding: array<u32, 3>,
    list: array<Splash, SPLASHES>,
}

// As in `points.wgsl`.
struct Impact {
    origin: vec3f,
    since: f32,
    towards: vec2f,
    power: u32,
    seed: u32,
}

struct Impacts {
    vertices: u32,
    count: atomic<u32>,
    first: vec2u,
    list: array<Impact>,
}

// As in `wash.rs`.
const SHIPS = 8;
const SPLASHES = 4096;
// Splashes farther from the eye are not seen, in metres.
const SPLASHES_TO = 30.0;

// As in `wash.rs`.
const CELLS = 512;
override CELL: f32 = 0.25;
// Whether this is the small square.
override HAS_OUTER = true;
const GRAVITY = 9.81;
// Water that is thinner does not flow, in metres.
const DRY = 0.002;
// How strongly sand holds back water that flows over it.
const FRICTION = 0.011;
// How fast sand above the sea swallows water, in metres per second.
const SOAKS = 0.0022;
// Deeper water is counted as this deep, or steps would have to be shorter.
override DEEPEST: f32 = 4.0;
// Cells at the border that are always those of the formula. Steps leave them alone, as next to
// them the square goes on at its other end.
const EDGE = 3.0;
// Groups take turns with the formula, which costs more than all else: each one has it in one of so
// many frames.
const TURNS = 4u;
// In how many cells more the water becomes that of the border.
const BORDER = 40.0;
// Higher sand never gets wet, in metres over the water at rest.
const HIGH = 2.2;
// Whether this is the last step of a frame, which also lets waves in, and water into the sand.
override IS_LAST = false;

// A group works on 16 x 16 cells. It reads them and those around once.
const GROUP = 16;
const WIDE = GROUP + 4;
const SIDES = GROUP + 1;
var<workgroup> cells: array<vec4f, WIDE * WIDE>;
// The new speeds of the cells of the group, and of a row before them.
var<workgroup> speeds: array<vec2f, SIDES * SIDES>;
var<workgroup> wet_cells: atomic<u32>;

// A cell, counted from the lowest one of the group.
fn at(c: vec2i) -> vec4f {
    return cells[(c.y + 2) * WIDE + c.x + 2];
}

// Every invocation reads its part.
fn read_cells(group: vec2u, index: u32) {
    let corner = vec2i(group * u32(GROUP)) - 2;
    for (var i = i32(index); i < WIDE * WIDE; i += GROUP * GROUP) {
        let c = corner + vec2i(i % WIDE, i / WIDE);
        let cell = textureLoad(state, c & vec2i(CELLS - 1), 0);
        cells[i] = cell;
        if cell.x > 0.0 {
            atomicStore(&wet_cells, 1u);
        }
    }
}

fn place_of(cell: vec2i) -> vec2f {
    return (vec2f(cell) + 0.5) * CELL;
}

// Shallow channels and humps that waves leave in the sand. Land has none so small, so this is only
// for the flow. It repeats with every sector.
fn uneven(place: vec2f, depth: f32) -> f32 {
    let near = smoothstep(-2.2, -1.2, depth) * (1.0 - smoothstep(0.3, 1.0, depth));
    if near <= 0.0 {
        return 0.0;
    }
    let p = place * (TURN / 1024.0);
    let bend = vec2f(sin(dot(p, vec2f(61.0, -43.0))), sin(dot(p, vec2f(37.0, 71.0)) + 1.7));
    let wide = sin(dot(p, vec2f(127.0, 89.0)) + 1.6 * bend.x) * sin(dot(p, vec2f(-97.0, 139.0)) + 1.3 * bend.y);
    if CELL > 0.5 {
        return near * 0.021 * wide;
    }
    let small = sin(dot(p, vec2f(431.0, -283.0)) + 2.1 * bend.y) * sin(dot(p, vec2f(311.0, 467.0)) + 1.9 * bend.x + wide);
    let least = sin(dot(p, vec2f(1021.0, 607.0)) + 2.0 * small) * sin(dot(p, vec2f(-683.0, 1153.0)) + 2.0 * wide);
    return near * (0.021 * wide + 0.011 * small + 0.004 * least);
}

// How high the ground of a cell is over the water at rest.
fn ground_of(beach: Beach, place: vec2f) -> f32 {
    let depth = min(beach.coast.depth, DEEPEST);
    return -depth + uneven(place, depth);
}

// The water of the formula at a place: how deep it is and how it flows.
fn formula(beach: Beach, rest: vec2f, ground: f32) -> vec3f {
    let coast = beach.coast;
    if !has_surf(coast) {
        return vec3f(max(-ground, 0.0), 0.0, 0.0);
    }
    var fronts = fronts_at(coast, rest + water.corner, CELL);
    let lifted = lift(coast, &fronts, 0.0, 0.0);
    let deep = max(lifted.height - ground, 0.0);
    let ahead = normalize(coast.towards);
    // A wave that runs on carries its own height along.
    let still = max(coast.depth, 0.35);
    var flow = ahead * clamp(lifted.height * sqrt(GRAVITY / still), -2.0, 4.0);
    if lifted.currents.z > 0.004 {
        let sheet = ahead * ((lifted.currents.x + lifted.currents.y) / lifted.currents.z);
        flow = mix(flow, sheet, 1.0 - smoothstep(0.0, 0.5, coast.depth));
    }
    return vec3f(deep, flow * step(DRY, deep));
}

// The water of the wide square at a place with ground of this height.
fn outer_water(place: vec2f, ground: f32) -> vec3f {
    let seen = wash_smooth(outer_surface, smooth_sampler, place, WASH_WIDE, 0);
    // Its edge is where the film ends. Deeper water is level, whatever the ground is like.
    let deep = max(mix(seen.y, seen.x - ground, smoothstep(0.1, 0.4, seen.y)), 0.0);
    return vec3f(deep, seen.zw * step(DRY, deep));
}

// Gives water to cells that have just come into the square.
@compute @workgroup_size(8, 8)
fn fill(@builtin(global_invocation_id) id: vec3u) {
    let cell = wash.corner + vec2i(id.xy);
    let place = place_of(cell);
    let beach = beach_at(place - water.corner);
    let ground = ground_of(beach, place);
    var found: vec3f;
    var bubbles: vec4f;
    var ways = vec4f(0.0);
    if HAS_OUTER {
        found = outer_water(place, ground);
        bubbles = textureSampleLevel(outer_foam, smooth_sampler, place / WASH_WIDE, 0.0);
        ways = textureSampleLevel(outer_drift, smooth_sampler, place / WASH_WIDE, 0.0);
    } else {
        found = formula(beach, place - water.corner, ground);
        bubbles = vec4f(0.0, 0.0, 0.0, smoothstep(DRY, 0.02, found.x));
    }
    let texel = cell & vec2i(CELLS - 1);
    textureStore(next_state, texel, vec4f(found, ground + bottom.raise));
    textureStore(next_foam, texel, bubbles);
    textureStore(next_drift, texel, ways);
}

// How much water goes through a side, for each metre of it.
fn through(low: vec4f, high: vec4f, speed: f32) -> f32 {
    return speed * select(high.x, low.x, speed > 0.0);
}

// What pushes water from one cell to the next: the difference in height, but not against a step
// that is higher than the water.
fn push(low: vec4f, high: vec4f) -> f32 {
    let sill = max(low.w, high.w);
    return max(high.x + high.w, sill) - max(low.x + low.w, sill);
}

// The speeds through the upper sides of a cell after a step.
fn speed_at(c: vec2i) -> vec2f {
    let x = vec2i(1, 0);
    let z = vec2i(0, 1);
    let here = at(c);
    let east = at(c + x);
    let north = at(c + z);
    let west = at(c - x);
    let south = at(c - z);
    // Most of the land.
    if here.x + east.x + north.x + west.x + south.x < DRY {
        return vec2f(0.0);
    }
    let east_2 = at(c + 2 * x);
    let north_2 = at(c + 2 * z);
    let north_east = at(c + x + z);
    let south_east = at(c + x - z);
    let north_west = at(c - x + z);

    // Through the sides around, in the names of the cells that they belong to.
    let q_here = through(here, east, here.y);
    let q_west = through(west, here, west.y);
    let q_east = through(east, east_2, east.y);
    let q_north = through(north, north_east, north.y);
    let q_north_west = through(north_west, north, north_west.y);
    let p_here = through(here, north, here.z);
    let p_south = through(south, here, south.z);
    let p_north = through(north, north_2, north.z);
    let p_east = through(east, north_east, east.z);
    let p_south_east = through(south_east, east, south_east.z);

    let fastest = 0.24 * CELL / wash.step;
    var speed = vec2f(0.0);
    let deep = 0.5 * (vec2f(here.x) + vec2f(east.x, north.x));

    if deep.x > 0.5 * DRY {
        let u = here.y;
        let ahead = 0.5 * (q_here + q_east);
        let behind = 0.5 * (q_west + q_here);
        let left = 0.5 * (p_here + p_east);
        let right = 0.5 * (p_south + p_south_east);
        let carried = ahead * (select(east.y, u, ahead > 0.0) - u)
            - behind * (select(u, west.y, behind > 0.0) - u)
            + left * (select(north.y, u, left > 0.0) - u)
            - right * (select(u, south.y, right > 0.0) - u);
        let side = 0.25 * (here.z + east.z + south.z + south_east.z);
        let force = carried / max(deep.x, 0.01) + GRAVITY * push(here, east);
        let slowed = 1.0 + wash.step * FRICTION * length(vec2f(u, side)) / max(deep.x, 0.006);
        speed.x = clamp((u - wash.step / CELL * force) / slowed, -fastest, fastest);
    }
    if deep.y > 0.5 * DRY {
        let v = here.z;
        let ahead = 0.5 * (p_here + p_north);
        let behind = 0.5 * (p_south + p_here);
        let left = 0.5 * (q_here + q_north);
        let right = 0.5 * (q_west + q_north_west);
        let carried = ahead * (select(north.z, v, ahead > 0.0) - v)
            - behind * (select(v, south.z, behind > 0.0) - v)
            + left * (select(east.z, v, left > 0.0) - v)
            - right * (select(v, west.z, right > 0.0) - v);
        let side = 0.25 * (here.y + north.y + west.y + north_west.y);
        let force = carried / max(deep.y, 0.01) + GRAVITY * push(here, north);
        let slowed = 1.0 + wash.step * FRICTION * length(vec2f(v, side)) / max(deep.y, 0.006);
        speed.y = clamp((v - wash.step / CELL * force) / slowed, -fastest, fastest);
    }
    // Dry cells give nothing away.
    if here.x < DRY {
        speed = min(speed, vec2f(0.0));
    }
    if east.x < DRY {
        speed.x = max(speed.x, 0.0);
    }
    if north.x < DRY {
        speed.y = max(speed.y, 0.0);
    }
    return speed;
}

// Ships ride on the waves of the formula, so around them the water has to be the same. This is how
// strongly it is led there.
fn led_by_ships(place: vec2f) -> f32 {
    var near = 0.0;
    for (var i = 0; i < SHIPS; i++) {
        let ship = wash.ships[i];
        if ship.z <= 0.0 {
            break;
        }
        near = max(near, 1.0 - smoothstep(ship.z, ship.z + 5.0, distance(place, ship.xy)));
    }
    return 14.0 * near * near;
}

// One step: first all speeds, then the water that they carry.
@compute @workgroup_size(GROUP, GROUP)
fn flow(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) id: vec3u,
    @builtin(local_invocation_index) index: u32) {
    read_cells(group.xy, index);
    workgroupBarrier();
    let is_wet = atomicLoad(&wet_cells) != 0u;
    if is_wet {
        for (var i = i32(index); i < SIDES * SIDES; i += GROUP * GROUP) {
            speeds[i] = speed_at(vec2i(i % SIDES, i / SIDES) - 1);
        }
    }
    workgroupBarrier();
    let c = vec2i(id.xy);
    let texel = vec2i(group.xy * u32(GROUP)) + c;
    let cell = wash.first + ((texel - wash.first) & vec2i(CELLS - 1));
    let from_edge = min(cell - wash.first, wash.first + CELLS - 1 - cell);
    let edge = f32(min(from_edge.x, from_edge.y));
    let old = at(c);
    var here = old;
    if is_wet && edge >= EDGE {
        let west = at(c - vec2i(1, 0));
        let south = at(c - vec2i(0, 1));
        let speed = speeds[(c.y + 1) * SIDES + c.x + 1];
        let from_west = speeds[(c.y + 1) * SIDES + c.x].x;
        let from_south = speeds[c.y * SIDES + c.x + 1].y;
        let out = through(old, at(c + vec2i(1, 0)), speed.x) + through(old, at(c + vec2i(0, 1)), speed.y);
        let into = through(west, old, from_west) + through(south, old, from_south);
        here = vec4f(max(old.x + wash.step / CELL * (into - out), 0.0), speed, old.w);
    }
    if IS_LAST {
        let ground = here.w - bottom.raise;
        // Waves break in water that is hardly deeper than they are high. Before that they are those
        // of the formula, which the small square gets from the wide one.
        let deep = min(1.5 + 1.2 * water.surf, DEEPEST - 1.2);
        let border = 1.0 - smoothstep(EDGE, EDGE + BORDER, edge);
        let led = max(5.0 * smoothstep(deep, deep + 1.2, -ground), 9.0 * border * border);
        var by_formula = led_by_ships(place_of(cell));
        if !HAS_OUTER && (group.x + 2u * group.y + wash.count) % TURNS == 0u {
            by_formula = max(by_formula, f32(TURNS) * led);
        }
        if HAS_OUTER && led > 0.01 && ground < HIGH {
            let found = outer_water(place_of(cell), ground);
            let part = select(1.0 - exp(-led * wash.frame), 1.0, edge < EDGE);
            here = vec4f(mix(here.xyz, found, part), here.w);
        }
        if by_formula > 0.01 && ground < HIGH {
            let rest = place_of(cell) - water.corner;
            let beach = beach_at(rest);
            if !HAS_OUTER && border > 0.0 {
                // The exact ground may have become known only after the cell was filled.
                here.w = ground_of(beach, place_of(cell)) + bottom.raise;
            }
            let found = formula(beach, rest, here.w - bottom.raise);
            let part = select(1.0 - exp(-by_formula * wash.frame), 1.0, !HAS_OUTER && edge < EDGE);
            here = vec4f(mix(here.xyz, found, part), here.w);
        }
        if ground > 0.0 {
            here.x = max(here.x - SOAKS * wash.frame, 0.0);
        }
    }
    textureStore(next_state, texel, here);
}

// Four even numbers from 0 to 1.
fn scatter(seed: vec3u) -> vec4f {
    var x = (seed.x * 0x9E3779B9u) ^ (seed.y * 0x85EBCA6Bu) ^ (seed.z * 0xC2B2AE35u);
    var out = vec4u(x) + vec4u(1u, 2u, 3u, 4u) * 0x9E3779B9u;
    out = (out ^ (out >> vec4u(16u))) * 0x85EBCA6Bu;
    out = (out ^ (out >> vec4u(13u))) * 0xC2B2AE35u;
    return vec4f(out ^ (out >> vec4u(16u))) / 4294967296.0;
}

// Throws water into the air where it hits something: the water that runs back down the beach, or
// a wall. Waves that break farther out throw none.
fn splash(near: vec2i, texel: vec2i, cell: vec2i, here: vec4f, flow: vec2f, together: f32) {
    let rest = place_of(cell) - water.corner;
    let away = length(vec3f(rest.x, water.level, rest.y));
    if water.spray <= 0.0 || here.x < 0.03 || away > SPLASHES_TO || wash.frame <= 0.0 {
        return;
    }
    let level = here.x + here.w;
    let still = bottom.raise - here.w;
    // How fast it closes in on itself, in metres per second.
    let closing = together * CELL;
    var hit = closing * (1.0 - smoothstep(0.25, 0.6, still));
    var is_wall = 0.0;
    var uphill = vec2f(0.0);
    var highest = level;
    // From high water to low water.
    var down = vec2f(0.0);
    for (var i = 0; i < 4; i++) {
        let side = array(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[i];
        let other = at(near + side);
        uphill += vec2f(side) * other.w;
        highest = max(highest, select(0.0, other.x + other.w, other.x > DRY));
        down -= vec2f(side) * (max(other.x + other.w, level - 0.3) - level);
        let against = dot(vec2f(side), flow) * step(level + 0.12, other.w);
        is_wall = max(is_wall, against);
    }
    hit = max(hit, 1.4 * is_wall);
    let strength = smoothstep(0.08, 0.9, hit) * smoothstep(0.03, 0.16, here.x);
    let chance = scatter(vec3u(vec2u(texel), bitcast<u32>(water.time)));
    // For each cell and second.
    if chance.x >= 3.0 * strength * wash.frame {
        return;
    }
    // A front runs from high water to low water, whichever way the water in it flows, and as fast
    // as it has to for no water to get lost between both sides. Slower drops would stay behind.
    var towards = down / max(length(down), 1e-4);
    let step = vec2i(round(2.0 * towards));
    let behind = at(near - step);
    let ahead = at(near + step);
    let carried = behind.x * dot(behind.yz, towards) - ahead.x * dot(ahead.yz, towards);
    let fast = clamp(carried / max(behind.x - ahead.x, 0.05), 0.0, 3.4);
    // Where the front is drawn. See `points.wgsl`.
    let place = place_of(cell) + (flow * LEANS + 0.6 * towards) * smoothstep(0.05, 0.3, here.x);
    let turned = 1.2 * (chance.y - 0.5);
    towards = vec2f(towards.x * cos(turned) - towards.y * sin(turned), towards.x * sin(turned) + towards.y * cos(turned));
    let size = 0.55 + 0.9 * chance.z * chance.z;
    // A front is a few cells wide, so the whole of it closes in faster.
    let up = min((1.5 * hit + 0.5 * sqrt(GRAVITY * here.x)) * size, 3.3);
    let along = 1.15 * fast;
    let grade = clamp(dot(uphill, towards) / (2.0 * CELL), 0.0, 0.25);
    let weight = min(1.0, 0.3 + 0.9 * strength) * (1.0 - smoothstep(0.6, 1.0, away / SPLASHES_TO));
    let slot = atomicAdd(&splashes.next, 1u) % u32(SPLASHES);
    splashes.list[slot] = Splash(place, mix(level, highest, 0.6) - bottom.raise, water.time, towards,
        pack4x8unorm(vec4f(along / 4.0, up / 5.0, weight, grade * 4.0)), bitcast<u32>(chance.w));
}

// Finds the splashes that are still in the air.
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let found = splashes.list[id.x];
    let power = unpack4x8unorm(found.power);
    if power.z <= 0.0 {
        return;
    }
    // Time begins again after 3276.8 s, and places after a sector.
    var since = water.time - found.born;
    since += select(0.0, 3276.8, since < -1600.0);
    // As in `spray.wgsl`.
    if since < 0.0 || since > 0.39 + 2.0 * 1.42 * 5.0 * power.y / GRAVITY {
        return;
    }
    var rest = found.place - water.corner;
    rest -= 1024.0 * round(rest / 1024.0);
    let slot = atomicAdd(&spray.count, 1u);
    spray.list[slot] = Impact(vec3f(rest.x, water.level + found.height, rest.y), since, found.towards, found.power, found.seed);
}

// Moves foam with the water, and works out what is seen of it all.
@compute @workgroup_size(GROUP, GROUP)
fn show(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) id: vec3u,
    @builtin(local_invocation_index) index: u32) {
    read_cells(group.xy, index);
    workgroupBarrier();
    let near = vec2i(id.xy);
    let c = vec2i(group.xy * u32(GROUP)) + near;
    let cell = wash.first + ((c - wash.first) & vec2i(CELLS - 1));
    let here = at(near);
    if here.w - bottom.raise > HIGH + 0.3 && here.x <= DRY {
        // Most of the land.
        textureStore(next_foam, c, vec4f(0.0));
        textureStore(next_drift, c, vec4f(0.0));
        textureStore(surface, c, vec4f(here.w - bottom.raise, -0.25, 0.0, 0.0));
        textureStore(bends, c, vec4f(0.0));
        return;
    }
    let west = at(near - vec2i(1, 0));
    let south = at(near - vec2i(0, 1));
    let is_wet = here.x > DRY;
    let flow = 0.5 * vec2f(here.y + west.y, here.z + south.z);

    // Where this water was in the last frame. The first water in a dry cell comes from the one
    // behind it, however short its way was, or the edge would lose all that it carries.
    let speed = length(flow);
    var dry_side = vec2f(0.0);
    if is_wet && here.x < 0.12 {
        for (var i = 0; i < 4; i++) {
            let side = array(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[i];
            dry_side += vec2f(side) * (1.0 - step(DRY, at(near + side).x));
        }
    }
    let onto_dry = dot(flow, dry_side);
    let first_water = 1.0 - smoothstep(0.008, 0.05, here.x);
    let way = max(speed * wash.frame / CELL, 0.8 * first_water * smoothstep(0.1, 0.4, onto_dry));
    let back = flow / max(speed, 1e-4) * way;
    let from_place = (vec2f(c) + 0.5 - back) / f32(CELLS);
    let old = textureLoad(foam, c, 0);
    var found = textureSampleLevel(foam, smooth_sampler, from_place, 0.0);
    // The pattern goes on over water that has just come, so it gets the way of the water behind it.
    // Where water turns, neighbours part, which would pull the pattern into threads. So they
    // slowly agree on a way.
    let place = (vec2f(c) + 0.5) / f32(CELLS);
    let apart = 1.5 / f32(CELLS);
    let around = 0.25 * (textureSampleLevel(drift, smooth_sampler, place + vec2f(apart, 0.0), 0.0)
        + textureSampleLevel(drift, smooth_sampler, place - vec2f(apart, 0.0), 0.0)
        + textureSampleLevel(drift, smooth_sampler, place + vec2f(0.0, apart), 0.0)
        + textureSampleLevel(drift, smooth_sampler, place - vec2f(0.0, apart), 0.0));
    var moved = around;
    if is_wet {
        moved = textureSampleLevel(drift, smooth_sampler, from_place, 0.0) + flow.xyxy * wash.frame;
        moved = mix(moved, around, 1.0 - exp(-wash.frame * 9.0));
    }
    moved = select(moved, vec4f(0.0), (wash.again != vec2u(0u)).xxyy);

    // Water that runs into other water turns into foam: at the front of a wave, and where it meets
    // what runs back.
    let together = (west.y - here.y + south.z - here.z) / CELL;
    // A front is a few cells wide, so in larger ones the same front closes in more slowly.
    var breaks = smoothstep(1.0, 3.2, together * sqrt(CELL / 0.25)) * smoothstep(0.012, 0.06, here.x);
    // The edge that runs up the sand pushes a line of bubbles along.
    breaks = max(breaks, 0.8 * smoothstep(0.12, 0.6, onto_dry));
    let turns = 1.0 - exp(-wash.frame * 14.0 * breaks);
    found.x = mix(found.x, 1.0, turns);
    found.z = mix(found.z, 1.0, turns);
    // New foam turns into lace, which bursts sooner where it lies on sand.
    let thin = 1.0 - smoothstep(0.01, 0.10, here.x);
    let ages = found.x * (1.0 - exp(-wash.frame / 0.9));
    found.x -= ages;
    found.y = min(found.y + 0.6 * ages, 0.6);
    found.y *= exp(-wash.frame / mix(4.2, 2.4, thin));
    found.z *= exp(-wash.frame / 2.2);
    if !is_wet {
        found = vec4f(old.xyz * exp(-wash.frame * vec3f(4.0, 1.6, 5.0)), 0.0);
    }
    // Sand gets wet at once and dries slowly.
    found.w = max(old.w * exp(-wash.frame / 14.0), smoothstep(DRY, 0.012, here.x));
    if HAS_OUTER {
        // At the border foam is that of the wide square as well.
        let from_edge = min(cell - wash.first, wash.first + CELLS - 1 - cell);
        let border = 1.0 - smoothstep(EDGE, EDGE + BORDER, f32(min(from_edge.x, from_edge.y)));
        if border > 0.0 {
            let outside = place_of(cell) / WASH_WIDE;
            let part = 1.0 - exp(-9.0 * border * border * wash.frame);
            found = mix(found, textureSampleLevel(outer_foam, smooth_sampler, outside, 0.0), part);
            moved = mix(moved, textureSampleLevel(outer_drift, smooth_sampler, outside, 0.0), part);
        }
    }
    textureStore(next_foam, c, found);
    if HAS_OUTER {
        splash(near, c, cell, here, flow, together);
    }
    textureStore(next_drift, c, moved);

    // The surface goes on a little into the dry sand, so that its edge is not that of cells.
    var sum = 0.0;
    var many = 0.0;
    var slope = vec2f(0.0);
    var heights: array<f32, 9>;
    for (var i = 0; i < 9; i++) {
        let step = vec2i(i % 3, i / 3) - 1;
        let other = at(near + step);
        let height = other.x + other.w;
        let weight = select(0.0, 1.0 / f32(1 + dot(step, step)), other.x > DRY);
        sum += height * weight;
        many += weight;
        heights[i] = select(1e6, height, other.x > DRY);
    }
    let depth = bottom.raise - here.w;
    var film = here.x;
    var level = here.x + here.w;
    if !is_wet {
        film = -0.25;
        if many > 0.0 {
            film = clamp(sum / many - here.w, -0.25, -DRY);
        }
        level = here.w;
    }
    for (var i = 0; i < 9; i++) {
        heights[i] = select(heights[i], level, heights[i] > 1e5);
    }
    slope.x = (heights[2] + 2.0 * heights[5] + heights[8]) - (heights[0] + 2.0 * heights[3] + heights[6]);
    slope.y = (heights[6] + 2.0 * heights[7] + heights[8]) - (heights[0] + 2.0 * heights[1] + heights[2]);
    slope /= 8.0 * CELL;
    // Points of the water are moved along with it, see `points.wgsl`, which makes fronts steeper.
    slope /= 1.0 - LEANS * clamp(together, 0.0, 0.62 / LEANS) * smoothstep(0.1, 0.4, here.x);
    // The land has no such humps, so thin water lies on what is drawn there.
    let hump = uneven(place_of(cell), depth) * (1.0 - smoothstep(0.03, 0.3, here.x));
    textureStore(surface, c, vec4f(level - bottom.raise - hump, film, flow));
    textureStore(bends, c, vec4f(slope, breaks, found.w));
}

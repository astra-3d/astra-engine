// Finds the cells of Regolith meshes to draw, puts their corners in place and lists the
// triangles that are seen. Needs `scene.wgsl`, `hidden.wgsl` and `plant.wgsl`. `cells.rs` has the same layouts.

// The words of a corner in the pool, in this order.
struct Corner {
    position: vec3f,
    parent: u32,
    normal: vec3f,
    error: f32,
    uv: vec2f,
}

struct Cell {
    middle: vec3f,
    radius: f32,
    seen_middle: vec3f,
    seen_radius: f32,
    error: f32,
    // The number of a chunk in the higher half, and a place in it.
    words: u32,
    corner_count: u32,
    triangle_count: u32,
    children: u32,
    child_count: u32,
    materials: u32,
}

// A corner in its place. The vertex buffer of the draw has the same layout.
struct Placed {
    place: vec3f,
    normal: u32,
    uv: vec2f,
    material: u32,
    // The slot of the instance, or a colour that tells how it is drawn.
    thing: u32,
}

struct Counts {
    // The two lists of cells to look into take turns.
    open: array<atomic<u32>, 2>,
    round: u32,
    cells: atomic<u32>,
    corners: atomic<u32>,
    indices: atomic<u32>,
    // Only told, and not used here.
    instances: atomic<u32>,
    tested: atomic<u32>,
    listed: atomic<u32>,
    whole: atomic<u32>,
    whole_high: atomic<u32>,
    // How much more than asked for is allowed, because there was no room.
    strain: f32,
    // Whether a list of open cells was too short.
    is_short: u32,
    // What the finest attempt needed.
    wanted_cells: u32,
    wanted_corners: u32,
    wanted_listed: u32,
    wanted_open: u32,
    // What the first turn has left for the second, and what is hidden in that as well.
    late: atomic<u32>,
    hidden: atomic<u32>,
    // Where the second turn begins.
    first_cell: u32,
    first_corner: u32,
    first_listed: u32,
    first_index: u32,
    // What is asked for of each track, see `stream.rs`.
    asks: array<atomic<u32>>,
}

struct Settings {
    // What is allowed at a distance of one metre, in metres.
    allowance: f32,
    // What is allowed everywhere, in metres.
    least: f32,
    size: vec2f,
    // What the colours of the corners tell.
    shows: u32,
    open_room: u32,
    cell_room: u32,
    corner_room: u32,
    index_room: u32,
    // Whether the first index of each triangle has the kind of its material in the highest 8 bits,
    // for `sort.wgsl`: `MIXED`. Whether some materials are seen from both sides or move corners:
    // `SPECIAL`.
    how: u32,
    behind: Behind,
}

const MIXED: u32 = 1u;
const SPECIAL: u32 = 2u;
// Bits of a material that `buffers.rs` sets.
const MATERIAL: u32 = 0x3fffffu;
const BOTH_SIDES: u32 = 0x400000u;
const MOVES: u32 = 0x800000u;

const SHOWS_TRIANGLES: u32 = 1u;
const SHOWS_CELLS: u32 = 2u;
const SHOWS_DETAIL: u32 = 3u;
const SHOWS_MOVING: u32 = 4u;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> meshes: array<Mesh>;
@group(0) @binding(3) var<storage, read> sectors: array<vec2f>;
@group(0) @binding(4) var<storage, read> cells: array<Cell>;
@group(0) @binding(5) var<uniform> settings: Settings;
@group(0) @binding(6) var<storage, read_write> counts: Counts;
// An instance and a cell. The second half is for the other rounds.
@group(0) @binding(7) var<storage, read_write> open: array<vec2u>;
@group(0) @binding(8) var<storage, read_write> chosen: array<vec2u>;
// What `grains.wgsl` has counted. The fifth is how much more is allowed for things with loose parts.
@group(0) @binding(9) var<storage, read> loose: array<u32>;
// All data of meshes that is there. `pack.rs` tells how it is laid out.
@group(0) @binding(10) var<storage, read> words: array<u32>;
@group(0) @binding(11) var far_depth: texture_2d<f32>;
// Instances and cells that were hidden in the last picture.
@group(0) @binding(12) var<storage, read_write> late: array<vec2u>;
// Materials, with their kinds in the highest 8 bits and what is special about them below.
@group(1) @binding(0) var<storage, read> cell_materials: array<u32>;
@group(1) @binding(1) var<storage, read_write> placed: array<Placed>;
@group(1) @binding(2) var<storage, read_write> indices: array<u32>;
@group(2) @binding(0) var<storage, read_write> arguments: array<u32>;

fn eye_of(instance: Instance) -> Eye {
    let mesh = meshes[instance.mesh];
    let strain = select(counts.strain, bitcast<f32>(loose[4]), mesh.grains != 0u);
    let head = max(mesh.cells, mesh.grains) - 1u;
    let at = head + words[head + 7u];
    let floors = vec2f(bitcast<f32>(words[at]), bitcast<f32>(words[at + 1u]));
    return eye_on(instance, mesh, sectors[instance.sector], view.camera, vec2f(settings.allowance, settings.least) * strain, floors);
}

// Where the chunks are of the mesh whose corners are put in place.
struct Chunks {
    corners: u32,
    lists: u32,
}

fn chunks_of(mesh: Mesh) -> Chunks {
    let head = mesh.cells - 1u;
    let table = head + words[head + 6u];
    return Chunks(table + words[head + 10u] * 2u, table + words[head + 11u] * 2u);
}

fn corner_at(chunks: Chunks, i: u32) -> Corner {
    // 4096 of 10 words are in a chunk.
    let at = words[chunks.corners + (i >> 12u) * 2u] - 1u + (i & 4095u) * 10u;
    let ways = array(bitcast<vec4f>(vec4u(words[at], words[at + 1u], words[at + 2u], 0u)),
        bitcast<vec4f>(vec4u(words[at + 4u], words[at + 5u], words[at + 6u], words[at + 7u])));
    let uv = bitcast<vec2f>(vec2u(words[at + 8u], words[at + 9u]));
    return Corner(ways[0].xyz, words[at + 3u], ways[1].xyz, ways[1].w, uv);
}

fn is_seen(instance: Instance, middle: vec3f, radius: f32) -> bool {
    return is_in(view, instance, sectors[instance.sector], middle, radius);
}

fn is_hidden(instance: Instance, middle: vec3f, radius: f32) -> bool {
    let at = place(instance, sectors[instance.sector], middle, view.camera);
    return is_behind(settings.behind, at, radius * stretch(instance) + view.reach);
}

// Leaves a cell and all below it for the second turn, or out of that. Returns false if there is
// no room for it, then it has to be drawn now.
fn leave(slot: u32, cell: u32) -> bool {
    if settings.behind.turn == 1u {
        atomicAdd(&counts.hidden, 1u);
        return true;
    }
    let at = atomicAdd(&counts.late, 1u);
    if at < settings.open_room {
        late[at] = vec2u(slot, cell);
        return true;
    }
    return false;
}

// How much of a step is done.
fn share_of(eye: Eye, allowed: f32, error: f32) -> f32 {
    if eye.is_banded {
        return clamp(log2(max(allowed / error, 1e-9)) * 2.0 + 1.0, 0.0, 1.0);
    }
    return clamp(allowed / error * 2.0 - 1.0, 0.0, 1.0);
}

@compute @workgroup_size(64)
fn begin(@builtin(global_invocation_id) id: vec3u) {
    let slot = id.x;
    if slot >= view.instance_count {
        return;
    }
    let instance = instances[slot];
    if (instance.flags & LIVE) == 0u {
        return;
    }
    let mesh = meshes[instance.mesh];
    if mesh.cells == 0u || !is_seen(instance, mesh.center, mesh.radius) {
        return;
    }
    if still(instance, mesh, sectors[instance.sector], view.camera) == 0.0 {
        return;
    }
    if mesh.grains != 0u && eye_of(instance).is_far {
        // `grains.wgsl` draws all of it.
        return;
    }
    atomicAdd(&counts.instances, 1u);
    let whole = atomicAdd(&counts.whole, mesh.levels);
    if whole + mesh.levels < whole {
        // Forests have more in their files than fits into 32 bits.
        atomicAdd(&counts.whole_high, 1u);
    }
    let root = words[mesh.cells - 1u + 8u] - 1u;
    if is_hidden(instance, mesh.center, mesh.radius) && leave(slot, root) {
        return;
    }
    let at = atomicAdd(&counts.open[0], 1u);
    if at < settings.open_room {
        open[at] = vec2u(slot, root);
    }
}

// The second turn begins.
@compute @workgroup_size(1)
fn turn() {
    counts.first_cell = min(atomicLoad(&counts.cells), settings.cell_room);
    counts.first_corner = min(atomicLoad(&counts.corners), settings.corner_room);
    counts.first_listed = atomicLoad(&counts.listed);
    counts.first_index = min(atomicLoad(&counts.indices), settings.index_room) / 3u * 3u;
    atomicStore(&counts.cells, counts.first_cell);
    atomicStore(&counts.corners, counts.first_corner);
    atomicStore(&counts.indices, counts.first_index);
    atomicStore(&counts.open[0], 0u);
    atomicStore(&counts.open[1], 0u);
    counts.round = 0u;
    counts.is_short = 0u;
    arguments[0] = (min(atomicLoad(&counts.late), settings.open_room) + 63u) / 64u;
    arguments[1] = 1u;
    arguments[2] = 1u;
}

@compute @workgroup_size(64)
fn begin_rest(@builtin(global_invocation_id) id: vec3u) {
    if id.x < min(atomicLoad(&counts.late), settings.open_room) {
        atomicAdd(&counts.open[0], 1u);
        open[id.x] = late[id.x];
    }
}

// Goes on with the cells that the last round has found.
@compute @workgroup_size(1)
fn next() {
    let now = counts.round & 1u;
    let need = atomicLoad(&counts.open[now]);
    counts.wanted_open = max(counts.wanted_open, need);
    if need > settings.open_room {
        counts.is_short = 1u;
    }
    let count = min(need, settings.open_room);
    arguments[0] = (count + 31u) / 32u;
    arguments[1] = 1u;
    arguments[2] = 1u;
    atomicStore(&counts.open[1u - now], 0u);
    counts.round += 1u;
}

@compute @workgroup_size(32)
fn choose(@builtin(global_invocation_id) id: vec3u) {
    // `next` has counted up already.
    let now = 1u - (counts.round & 1u);
    if id.x >= min(atomicLoad(&counts.open[now]), settings.open_room) {
        return;
    }
    let first = open[now * settings.open_room + id.x];
    let instance = instances[first.x];
    let eye = eye_of(instance);
    // Three steps down the tree at once. Each cell has two below it at most.
    var cell_of: array<u32, 5>;
    var depth_of: array<u32, 5>;
    cell_of[0] = first.y;
    depth_of[0] = 0u;
    var left = 1u;
    var tested = 0u;
    // What is allowed at the nearest of them.
    var finest = 1e30;
    while left > 0u {
        left -= 1u;
        let i = cell_of[left];
        let depth = depth_of[left];
        if depth == 3u {
            let at = atomicAdd(&counts.open[1u - now], 1u);
            if at < settings.open_room {
                open[(1u - now) * settings.open_room + at] = vec2u(first.x, i);
            }
            continue;
        }
        let cell = cells[i];
        tested += 1u;
        if !is_seen(instance, cell.seen_middle, cell.seen_radius) {
            continue;
        }
        if is_hidden(instance, cell.seen_middle, cell.seen_radius) && leave(first.x, i) {
            continue;
        }
        let wanted = wanted_at(eye, max(distance(eye.at, cell.middle) - cell.radius, 0.0));
        let allowed = max(wanted, eye.floor);
        if cell.child_count > 0u {
            finest = min(finest, wanted);
        }
        // A little less, so that rounding never lets a step be missing.
        if cell.child_count > 0u && !(allowed > cell.error * 1.001) {
            for (var k = 0u; k < cell.child_count; k++) {
                cell_of[left] = cell.children + k;
                depth_of[left] = depth + 1u;
                left += 1u;
            }
            continue;
        }
        let at = atomicAdd(&counts.cells, 1u);
        atomicAdd(&counts.listed, cell.triangle_count);
        let is_apart = settings.shows == SHOWS_TRIANGLES;
        atomicAdd(&counts.corners, select(cell.corner_count, cell.triangle_count * 3u, is_apart));
        if at < settings.cell_room {
            chosen[at] = vec2u(first.x, i);
        }
    }
    atomicAdd(&counts.tested, tested);
    if finest < 1e30 {
        let head = meshes[instance.mesh].cells - 1u;
        atomicMax(&counts.asks[words[head + 9u] + 1u], ask_for(band_of(finest)));
    }
}

// Before each attempt but the first: if there is no room for what was chosen, all of it is
// chosen again and coarser. Leaving something out would make holes.
@compute @workgroup_size(1)
fn again() {
    let cells_ = atomicLoad(&counts.cells);
    let corners_ = atomicLoad(&counts.corners);
    let listed = atomicLoad(&counts.listed);
    counts.wanted_cells = max(counts.wanted_cells, cells_);
    counts.wanted_corners = max(counts.wanted_corners, corners_);
    counts.wanted_listed = max(counts.wanted_listed, listed);
    let fits = counts.is_short == 0u && cells_ <= settings.cell_room
        && corners_ <= settings.corner_room
        && counts.first_index + (listed - counts.first_listed) * 3u <= settings.index_room;
    atomicStore(&counts.open[0], 0u);
    atomicStore(&counts.open[1], 0u);
    counts.round = 0u;
    counts.is_short = 0u;
    arguments[0] = 0u;
    arguments[1] = 1u;
    arguments[2] = 1u;
    if fits {
        return;
    }
    counts.strain *= 4.0;
    atomicStore(&counts.cells, counts.first_cell);
    atomicStore(&counts.corners, counts.first_corner);
    atomicStore(&counts.listed, counts.first_listed);
    if settings.behind.turn == 1u {
        // The two turns differ in what is allowed now. That can only be seen for a frame or two.
        arguments[0] = (min(atomicLoad(&counts.late), settings.open_room) + 63u) / 64u;
        atomicStore(&counts.hidden, 0u);
        return;
    }
    arguments[0] = (view.instance_count + 63u) / 64u;
    atomicStore(&counts.late, 0u);
    atomicStore(&counts.tested, 0u);
    atomicStore(&counts.instances, 0u);
    atomicStore(&counts.whole, 0u);
    atomicStore(&counts.whole_high, 0u);
}

const ROW: u32 = 256u;

@compute @workgroup_size(1)
fn begin_placing() {
    let count = min(atomicLoad(&counts.cells), settings.cell_room) - counts.first_cell;
    // They were counted to know if there is room. Now each cell takes its part.
    atomicStore(&counts.corners, counts.first_corner);
    arguments[0] = min(count, ROW);
    arguments[1] = (count + ROW - 1u) / ROW;
    arguments[2] = 1u;
}

fn pack_normal(n: vec3f) -> u32 {
    let flat_ = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let turned = (1.0 - abs(flat_.yx)) * select(vec2f(-1.0), vec2f(1.0), flat_ >= vec2f());
    return pack2x16snorm(select(turned, flat_, n.z >= 0.0));
}

// Corners on the screen, in pixels, and how far in front of the camera.
var<workgroup> seen: array<vec3f, 384>;
const NOTHING: u32 = 0xffffffffu;
var<workgroup> job: vec2u;
var<workgroup> first_corner: u32;
var<workgroup> first_index: u32;
var<workgroup> kept: atomic<u32>;
var<workgroup> list: array<u32, 128>;

@compute @workgroup_size(64)
fn put(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) me: u32,
) {
    let number = group.y * ROW + group.x + counts.first_cell;
    if me == 0u {
        let count = min(atomicLoad(&counts.cells), settings.cell_room);
        job = select(vec2u(NOTHING), chosen[min(number, settings.cell_room - 1u)], number < count);
    }
    let what = workgroupUniformLoad(&job);
    if what.x == NOTHING {
        return;
    }
    let instance = instances[what.x];
    let cell = cells[what.y];
    let eye = eye_of(instance);
    let sector = sectors[instance.sector];
    let size = still(instance, meshes[instance.mesh], sector, view.camera);
    // Triangles need corners of their own to have a colour of their own.
    let is_apart = settings.shows == SHOWS_TRIANGLES;
    if me == 0u {
        let need = select(cell.corner_count, cell.triangle_count * 3u, is_apart);
        first_corner = atomicAdd(&counts.corners, need);
    }
    let begin = workgroupUniformLoad(&first_corner);
    let room = select(cell.corner_count, cell.triangle_count * 3u, is_apart);
    if begin + room > settings.corner_room {
        return;
    }

    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    let turn = mat3x3f(cross(y, z), cross(z, x), cross(x, y));
    let chunks = chunks_of(meshes[instance.mesh]);
    let cell_words = words[chunks.lists + (cell.words >> 16u) * 2u] - 1u + (cell.words & 0xffffu);
    let triangles = cell_words + cell.corner_count;
    let materials = meshes[instance.mesh].first_bucket;
    for (var i = me; i < room; i += 64u) {
        var word_at = i;
        if is_apart {
            word_at = extractBits(words[triangles + i / 3u], (i % 3u) * 10u, 10u);
        }
        let word = words[cell_words + word_at];
        // The place of a corner: part of the way to where its parent is, and so on.
        var corner = corner_at(chunks, word & 0x07ffffffu);
        var at = vec3f();
        var normal = vec3f();
        var uv = vec2f();
        var rest = 1.0;
        var moving = 0.0;
        // They are never more than a few, so this only ends what a damaged file has begun.
        for (var step = 0u; step < 1000u; step += 1u) {
            let share = share_of(eye, allowed_at(eye, distance(eye.at, corner.position)), corner.error);
            let stays = rest * (1.0 - share);
            at += corner.position * stays;
            normal += corner.normal * stays;
            uv += corner.uv * stays;
            rest *= share;
            moving = max(moving, min(stays, rest) * 2.0);
            if rest == 0.0 {
                break;
            }
            corner = corner_at(chunks, corner.parent);
        }
        var out: Placed;
        out.place = place(instance, sector, at * size, view.camera);
        out.normal = pack_normal(normalize(normal * turn));
        out.uv = uv;
        out.material = cell_materials[materials + (word >> 27u)] & MATERIAL;
        switch settings.shows {
            case SHOWS_TRIANGLES: {
                out.thing = pack4x8unorm(vec4f(color_of(what.y * 131u + i / 3u), 1.0));
            }
            case SHOWS_CELLS: {
                out.thing = pack4x8unorm(vec4f(color_of(what.y), 1.0));
            }
            case SHOWS_DETAIL: {
                let color = detail_color(cell.error / max(meshes[instance.mesh].radius, 1e-30));
                out.thing = pack4x8unorm(vec4f(color, 1.0));
            }
            case SHOWS_MOVING: {
                out.thing = pack4x8unorm(vec4f(mix(vec3f(0.12), vec3f(1.0, 0.45, 0.05), moving), 1.0));
            }
            default: {
                out.thing = what.x;
            }
        }
        placed[begin + i] = out;
        let clip = view.view_projection * vec4f(out.place, 1.0);
        if !is_apart || word_at < 384u {
            seen[word_at] = vec3f(
                (clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5) * settings.size,
                // Behind the near plane it cannot be divided.
                select(0.0, clip.w, clip.z < clip.w),
            );
        }
    }
    workgroupBarrier();

    for (var i = me; i < cell.triangle_count; i += 64u) {
        let word = words[triangles + i];
        let a = seen[word & 1023u];
        let b = seen[word >> 10u & 1023u];
        let c = seen[word >> 20u & 1023u];
        var special = 0u;
        if (settings.how & SPECIAL) != 0u {
            special = cell_materials[materials + (words[cell_words + (word & 1023u)] >> 27u)];
        }
        // Where the corners will be is only known when they are drawn.
        if (special & MOVES) == 0u && min(a.z, min(b.z, c.z)) > 0.0 {
            // Counter-clockwise is the front, and y goes down here.
            let ab = b.xy - a.xy;
            let ac = c.xy - a.xy;
            if (special & BOTH_SIDES) == 0u && ab.x * ac.y - ab.y * ac.x >= 0.0 {
                continue;
            }
            let low = min(a.xy, min(b.xy, c.xy));
            let high = max(a.xy, max(b.xy, c.xy));
            if any(high < vec2f()) || any(low > settings.size) {
                continue;
            }
            // Between the middles of pixels nothing is drawn. The graphics card rounds
            // places to a small part of a pixel.
            if any(ceil(low - 0.5 - 0.01) > floor(high - 0.5 + 0.01)) {
                continue;
            }
        }
        list[atomicAdd(&kept, 1u)] = i;
    }
    workgroupBarrier();

    if me == 0u {
        first_index = atomicAdd(&counts.indices, atomicLoad(&kept) * 3u);
    }
    let to = workgroupUniformLoad(&first_index);
    let count = atomicLoad(&kept);
    if to + count * 3u > settings.index_room {
        return;
    }
    for (var i = me; i < count; i += 64u) {
        let triangle = list[i];
        let word = words[triangles + triangle];
        var kind = 0u;
        if (settings.how & MIXED) != 0u {
            let part = words[cell_words + (word & 1023u)] >> 27u;
            kind = cell_materials[materials + part] & 0xff000000u;
        }
        for (var k = 0u; k < 3u; k++) {
            let own = extractBits(word, k * 10u, 10u);
            indices[to + i * 3u + k] = begin + select(own, triangle * 3u + k, is_apart) + select(0u, kind, k == 0u);
        }
    }
}

// The draw, and the counts for the CPU.
@compute @workgroup_size(1)
fn finish() {
    let count = min(atomicLoad(&counts.indices), settings.index_room) - counts.first_index;
    arguments[0] = count / 3u * 3u;
    arguments[1] = 1u;
    arguments[2] = counts.first_index;
    arguments[3] = 0u;
    arguments[4] = 0u;
}

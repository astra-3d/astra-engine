// Finds the cells of leaves, twigs and other loose things to draw, and sorts them by the kind of
// their material and by how many triangles they have. Needs `scene.wgsl`, `hidden.wgsl`
// and `plant.wgsl`.
// `grains.rs` tells how the words are laid out.

struct Settings {
    // What is allowed at a distance of one metre, in metres.
    allowance: f32,
    span_room: u32,
    cell_room: u32,
    // How many triangles are drawn at most.
    triangle_room: u32,
    // How it is shown: 0 for light.
    shows: u32,
    kinds: u32,
    // What is allowed everywhere, in metres.
    least: f32,
    behind: Behind,
}

struct Counts {
    spans: atomic<u32>,
    cells: atomic<u32>,
    triangles: atomic<u32>,
    instances: atomic<u32>,
    // How much more than asked for is allowed, because there was no room.
    strain: f32,
    // What the finest attempt needed.
    wanted_spans: u32,
    wanted_cells: u32,
    wanted_triangles: u32,
    whole: atomic<u32>,
    whole_high: atomic<u32>,
    // What the first turn has left for the second, and what is hidden in that as well.
    late: atomic<u32>,
    hidden: atomic<u32>,
    // Where the second turn begins.
    first_cell: u32,
    first_triangle: u32,
    // By the kind and the size. After them comes what is asked for of each track, see `stream.rs`.
    sizes: array<atomic<u32>>,
}

struct Draw {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

// Cells have 8, 16, 32, 64 or 128 triangles, and what is missing is drawn as nothing.
const SIZES: u32 = 5u;
// Cells of a span.
const LONG: u32 = 16u;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> meshes: array<Mesh>;
@group(0) @binding(3) var<storage, read> sectors: array<vec2f>;
@group(0) @binding(4) var<storage, read> words: array<u32>;
@group(0) @binding(5) var<uniform> settings: Settings;
@group(0) @binding(6) var<storage, read_write> counts: Counts;
// Of cells that stand together: the slot of the instance, the first one, how many there are with a
// bit for each that counts in the higher half, and how far the band and the end of its reach have come.
@group(0) @binding(7) var<storage, read_write> spans: array<vec4u>;
// The slot, the head of the cell, how far it has come, and the place of its material with its size.
@group(0) @binding(8) var<storage, read_write> found: array<vec4u>;
@group(0) @binding(9) var far_depth: texture_2d<f32>;
// Spans, and instances with a 0 for the cells, that were hidden in the last picture.
@group(0) @binding(10) var<storage, read_write> late: array<vec4u>;
@group(1) @binding(0) var<storage, read> materials: array<u32>;
@group(1) @binding(1) var<storage, read_write> sorted: array<vec4u>;
@group(1) @binding(2) var<storage, read_write> draws: array<Draw>;
@group(2) @binding(0) var<storage, read_write> arguments: array<u32>;

fn number(at: u32) -> f32 {
    return bitcast<f32>(words[at]);
}

fn ask(track: u32, band: f32) {
    atomicMax(&counts.sizes[settings.kinds * SIZES + track], ask_for(band));
}

// The rung of a list of them. `band` counts from the first one.
fn add(slot: u32, chunks: u32, table: u32, rungs: u32, band: f32, still_: f32) {
    let inside = clamp(band, 0.0, f32(rungs));
    let rung = min(u32(inside), rungs - 1u);
    let first = words[table + rung * 2u];
    let packed = words[table + rung * 2u + 1u];
    let count = packed & 0x3fffffffu;
    var part = inside - f32(rung);
    if (packed & 0x40000000u) != 0u {
        // It is for two bands, and this may be the second one.
        part = (part + f32(packed >> 31u)) * 0.5;
    }
    let how = pack2x16unorm(vec2f(part, still_));
    if count == 0u {
        return;
    }
    for (var c = first; c < first + count; c++) {
        // Where a chunk is and 1, and how many cells it has.
        let place = words[chunks + c * 2u];
        let cells = words[chunks + c * 2u + 1u];
        if place == 0u {
            continue;
        }
        let need = (cells + LONG - 1u) / LONG;
        let to = atomicAdd(&counts.spans, need);
        for (var i = 0u; i < need && to + i < settings.span_room; i++) {
            let count = min(cells - i * LONG, LONG);
            spans[to + i] = vec4u(slot, place - 1u + i * LONG * 12u, count | ((1u << count) - 1u) << 16u, how);
        }
    }
}

fn is_hidden(instance: Instance, sector: vec2f, middle: vec3f, radius: f32) -> bool {
    let at = place(instance, sector, middle, view.camera);
    return is_behind(settings.behind, at, radius * stretch(instance) + view.reach);
}

// The second turn begins.
@compute @workgroup_size(1)
fn turn() {
    counts.first_cell = min(atomicLoad(&counts.cells), settings.cell_room);
    counts.first_triangle = atomicLoad(&counts.triangles);
    atomicStore(&counts.cells, counts.first_cell);
    atomicStore(&counts.spans, 0u);
    for (var i = 0u; i < settings.kinds * SIZES; i++) {
        atomicStore(&counts.sizes[i], 0u);
    }
    arguments[0] = (min(atomicLoad(&counts.late), settings.span_room) + 63u) / 64u;
    arguments[1] = 1u;
    arguments[2] = 1u;
}

@compute @workgroup_size(64)
fn find_rest(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= min(atomicLoad(&counts.late), settings.span_room) {
        return;
    }
    let left = late[id.x];
    if left.z == 0u {
        look(left.x);
        return;
    }
    let to = atomicAdd(&counts.spans, 1u);
    if to < settings.span_room {
        spans[to] = left;
    }
}

@compute @workgroup_size(64)
fn find(@builtin(global_invocation_id) id: vec3u) {
    look(id.x);
}

fn look(slot: u32) {
    if slot >= view.instance_count {
        return;
    }
    let instance = instances[slot];
    if (instance.flags & LIVE) == 0u {
        return;
    }
    let mesh = meshes[instance.mesh];
    if mesh.grains == 0u {
        return;
    }
    let sector = sectors[instance.sector];
    let size = still(instance, mesh, sector, view.camera);
    if size == 0.0 || !is_in(view, instance, sector, mesh.center, mesh.radius) {
        return;
    }
    let head = mesh.grains - 1u;
    let floors = head + words[head + 7u];
    let first_ask = words[head + 9u];
    let of_whole = vec2f(number(floors), number(floors + 1u));
    let eye = eye_on(instance, mesh, sector, view.camera, vec2f(settings.allowance, settings.least) * counts.strain, of_whole);
    let bands = words[head + 1u];
    let piece_bands = words[head + 2u];
    let first_band = f32(words[head + 3u]);
    let tables = head + words[head + 5u];
    let chunks = head + words[head + 6u];
    let pieces = words[head];
    if settings.behind.turn == 0u && (mesh.cells == 0u || eye.is_far) {
        // The others are counted by `regolith.wgsl`.
        atomicAdd(&counts.instances, 1u);
        let whole = atomicAdd(&counts.whole, mesh.levels);
        if whole + mesh.levels < whole {
            // Forests have more in their files than fits into 32 bits.
            atomicAdd(&counts.whole_high, 1u);
        }
    }
    if is_hidden(instance, sector, mesh.center, mesh.radius) {
        if settings.behind.turn == 1u {
            atomicAdd(&counts.hidden, 1u);
            return;
        }
        let at = atomicAdd(&counts.late, 1u);
        if at < settings.span_room {
            late[at] = vec4u(slot, 0u, 0u, 0u);
            return;
        }
        // There is no room for it, so it has to be drawn now.
    }
    ask(first_ask, select(min(eye.wanted, mesh.far_band), eye.wanted, eye.wants_whole));
    if eye.is_far {
        add(slot, chunks, tables, bands, eye.whole - first_band, size);
        if eye.wants_whole {
            return;
        }
        // Its pieces are only asked for.
    }
    for (var i = 0u; i < pieces; i++) {
        let ball = head + 16u + i * 4u;
        let middle = vec3f(number(ball), number(ball + 1u), number(ball + 2u));
        let radius = number(ball + 3u);
        if !is_in(view, instance, sector, middle, radius) {
            continue;
        }
        let far = max(distance(eye.at, middle) - radius * 0.7, 0.0);
        let table = tables + (bands + i * piece_bands) * 2u;
        let wanted = band_at(eye, far);
        ask(first_ask + 2u + i, wanted);
        if !eye.is_far {
            let band = max(wanted, number(floors + 2u + i));
            add(slot, chunks, table, piece_bands, band - first_band, size);
        }
    }
}

// `find` has run. The next is `open`, for all spans.
@compute @workgroup_size(1)
fn next_spans() {
    let count = min(atomicLoad(&counts.spans), settings.span_room);
    arguments[0] = (count + 63u) / 64u;
    arguments[1] = 1u;
    arguments[2] = 1u;
}

@compute @workgroup_size(64)
fn open(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= min(atomicLoad(&counts.spans), settings.span_room) {
        return;
    }
    let span = spans[id.x];
    let instance = instances[span.x];
    let sector = sectors[instance.sector];
    let first = meshes[instance.mesh].first_bucket;
    var shown = 0u;
    var hidden = 0u;
    for (var i = 0u; i < (span.z & 31u); i++) {
        let head = span.y + i * 12u;
        let middle = vec3f(number(head), number(head + 1u), number(head + 2u));
        let radius = number(head + 3u);
        if (span.z >> (16u + i) & 1u) == 0u || !is_in(view, instance, sector, middle, radius) {
            continue;
        }
        if is_hidden(instance, sector, middle, radius) {
            hidden |= 1u << i;
        } else {
            shown |= 1u << i;
        }
    }
    if hidden != 0u {
        if settings.behind.turn == 1u {
            atomicAdd(&counts.hidden, countOneBits(hidden));
        } else {
            let at = atomicAdd(&counts.late, 1u);
            if at < settings.span_room {
                late[at] = vec4u(span.xy, (span.z & 31u) | hidden << 16u, span.w);
            } else {
                // There is no room for them, so they have to be drawn now.
                shown |= hidden;
            }
        }
    }
    for (; shown != 0u; shown &= shown - 1u) {
        let head = span.y + firstTrailingBit(shown) * 12u;
        let triangles = words[head + 10u] & 0x7fffu;
        let material = first + (words[head + 10u] >> 16u);
        let size = max(firstLeadingBit(max(triangles, 1u) * 2u - 1u), 3u) - 3u;
        let to = atomicAdd(&counts.cells, 1u);
        atomicAdd(&counts.triangles, triangles);
        if to < settings.cell_room {
            found[to] = vec4u(span.x, head, span.w, material | size << 28u);
            atomicAdd(&counts.sizes[(materials[material] >> 24u) * SIZES + size], 1u);
        }
    }
}

// Before each attempt but the first: if there is no room for what was found, all of it is looked
// for again and coarser. Leaving something out would make holes.
@compute @workgroup_size(1)
fn again() {
    let need = vec3u(atomicLoad(&counts.spans), atomicLoad(&counts.cells), atomicLoad(&counts.triangles));
    counts.wanted_spans = max(counts.wanted_spans, need.x);
    counts.wanted_cells = max(counts.wanted_cells, need.y);
    counts.wanted_triangles = max(counts.wanted_triangles, need.z);
    let fits = all(need <= vec3u(settings.span_room, settings.cell_room, settings.triangle_room));
    let is_first = settings.behind.turn == 0u;
    let count = select(min(atomicLoad(&counts.late), settings.span_room), view.instance_count, is_first);
    arguments[0] = select((count + 63u) / 64u, 0u, fits);
    arguments[1] = 1u;
    arguments[2] = 1u;
    if fits {
        return;
    }
    counts.strain *= 2.0;
    atomicStore(&counts.spans, 0u);
    atomicStore(&counts.cells, counts.first_cell);
    atomicStore(&counts.triangles, counts.first_triangle);
    atomicStore(&counts.hidden, 0u);
    if is_first {
        atomicStore(&counts.late, 0u);
        atomicStore(&counts.instances, 0u);
        atomicStore(&counts.whole, 0u);
        atomicStore(&counts.whole_high, 0u);
    }
    for (var i = 0u; i < settings.kinds * SIZES; i++) {
        atomicStore(&counts.sizes[i], 0u);
    }
}

// If the last attempt had room, nothing is open any more, and `open` does nothing.
@compute @workgroup_size(1)
fn next_again() {
    if arguments[0] != 0u {
        arguments[0] = (min(atomicLoad(&counts.spans), settings.span_room) + 63u) / 64u;
    }
}

@compute @workgroup_size(1)
fn add_sizes() {
    var sum = counts.first_cell;
    for (var i = 0u; i < settings.kinds * SIZES; i++) {
        let count = atomicLoad(&counts.sizes[i]);
        draws[i] = Draw(24u << (i % SIZES), count, 0u, sum);
        // From now on, where the next one goes.
        atomicStore(&counts.sizes[i], sum);
        sum += count;
    }
    arguments[0] = (min(atomicLoad(&counts.cells), settings.cell_room) - counts.first_cell + 63u) / 64u;
    arguments[1] = 1u;
    arguments[2] = 1u;
}

@compute @workgroup_size(64)
fn sort_cells(@builtin(global_invocation_id) id: vec3u) {
    let place_ = counts.first_cell + id.x;
    if place_ >= min(atomicLoad(&counts.cells), settings.cell_room) {
        return;
    }
    let cell = found[place_];
    let material = materials[cell.w & 0x0fffffffu];
    let to = atomicAdd(&counts.sizes[(material >> 24u) * SIZES + (cell.w >> 28u)], 1u);
    sorted[to] = vec4u(cell.xyz, (material & 0x3fffffu) | settings.shows << 22u);
}

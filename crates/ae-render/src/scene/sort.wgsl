// Sorts the triangles of Regolith meshes by the kind of their material, so that each kind can be
// drawn with its own shader.

struct Draw {
    index_count: atomic<u32>,
    instance_count: u32,
    first_index: u32,
    base_vertex: u32,
    first_instance: u32,
}

// The highest 8 bits of the first index of a triangle are the kind.
@group(0) @binding(0) var<storage, read> indices: array<u32>;
// The draw of all of them.
@group(0) @binding(1) var<storage, read> all: array<u32, 5>;
@group(0) @binding(2) var<storage, read_write> draws: array<Draw>;
// Where the next triangle of each kind goes.
@group(0) @binding(3) var<storage, read_write> next: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> sorted: array<u32>;
@group(1) @binding(0) var<storage, read_write> arguments: array<u32>;

// The triangles of a group, and how many kinds there can be: `MAX_KINDS`.
const SIZE: u32 = 256u;

@compute @workgroup_size(1)
fn begin_sorting() {
    for (var i = 0u; i < arrayLength(&draws); i++) {
        atomicStore(&draws[i].index_count, 0u);
    }
    arguments[0] = (all[0] / 3u + SIZE - 1u) / SIZE;
    arguments[1] = 1u;
    arguments[2] = 1u;
}

fn kind_of(triangle: u32) -> u32 {
    return indices[all[2] + triangle * 3u] >> 24u;
}

// Each group of triangles counts for itself first. Neighbours are mostly of one kind, so the
// counts of all are touched once or twice for each group and not for each triangle.
var<workgroup> own: array<atomic<u32>, SIZE>;
var<workgroup> first: array<u32, SIZE>;

@compute @workgroup_size(256)
fn count_kinds(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) me: u32) {
    if id.x < all[0] / 3u {
        atomicAdd(&own[kind_of(id.x)], 3u);
    }
    workgroupBarrier();
    let count = atomicLoad(&own[me]);
    if count > 0u {
        atomicAdd(&draws[me].index_count, count);
    }
}

@compute @workgroup_size(1)
fn add_up() {
    var sum = all[2];
    for (var i = 0u; i < arrayLength(&draws); i++) {
        draws[i].instance_count = 1u;
        draws[i].first_index = sum;
        draws[i].base_vertex = 0u;
        draws[i].first_instance = 0u;
        atomicStore(&next[i], sum);
        sum += atomicLoad(&draws[i].index_count);
    }
}

@compute @workgroup_size(256)
fn spread(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) me: u32) {
    let is_there = id.x < all[0] / 3u;
    var kind = 0u;
    var to = 0u;
    if is_there {
        kind = kind_of(id.x);
        to = atomicAdd(&own[kind], 3u);
    }
    workgroupBarrier();
    let count = atomicLoad(&own[me]);
    if count > 0u {
        first[me] = atomicAdd(&next[me], count);
    }
    workgroupBarrier();
    if is_there {
        to += first[kind];
        for (var k = 0u; k < 3u; k++) {
            sorted[to + k] = indices[all[2] + id.x * 3u + k] & 0xffffffu;
        }
    }
}

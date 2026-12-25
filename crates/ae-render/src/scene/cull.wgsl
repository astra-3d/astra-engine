// Writes a list of the visible instances of each primitive, and how many there are. Things that
// are small in the picture are drawn with fewer triangles.

struct Mesh {
    center: vec3f,
    radius: f32,
    first_bucket: u32,
    bucket_count: u32,
    levels: u32,
    // How far the meshes with fewer triangles are from it, in metres.
    errors: vec4f,
    grains: u32,
    far_band: f32,
    last_band: f32,
    // It gets smaller on the way to this distance, and is gone there. 0 for one that stays.
    reach: f32,
}

struct Draw {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

// In pixels. The same as in detail.rs.
const TOLERANCE: f32 = 0.4;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> meshes: array<Mesh>;
// The material of each, and its draw. Draws are sorted by the kind of the material.
@group(0) @binding(3) var<storage, read> buckets: array<vec2u>;
@group(0) @binding(4) var<storage, read_write> draws: array<Draw>;
// The slot and the material of each visible instance. The highest 10 bits are how much of its size
// it has lost.
@group(0) @binding(5) var<storage, read_write> visible: array<vec2u>;
@group(0) @binding(6) var<storage, read> sectors: array<vec2f>;

// An upper bound for how much the matrix stretches any direction. Exact without shear.
fn stretch(instance: Instance) -> f32 {
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    let s = transpose(m) * m;
    let sums = abs(s[0]) + abs(s[1]) + abs(s[2]);
    return sqrt(max(sums.x, max(sums.y, sums.z)));
}

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3u) {
    let slot = id.x;
    if slot >= view.instance_count {
        return;
    }
    let instance = instances[slot];
    if (instance.flags & LIVE) == 0u {
        return;
    }
    let mesh = meshes[instance.mesh];
    if mesh.bucket_count == 0u {
        // It has cells, see `regolith.wgsl`.
        return;
    }
    let center = place(instance, sectors[instance.sector], mesh.center, view.camera);
    let scale = stretch(instance);
    let radius = mesh.radius * scale + view.reach;
    for (var i = 0u; i < 5u; i++) {
        let plane = view.planes[i];
        if dot(plane.xyz, center) + plane.w < -radius {
            return;
        }
    }
    var lost = 0u;
    if mesh.reach > 0.0 {
        let far = length(place(instance, sectors[instance.sector], vec3f(), view.camera));
        lost = u32(saturate(1.0 - (mesh.reach - far) / (mesh.reach * 0.2)) * 1023.0);
        if lost == 1023u {
            return;
        }
    }
    // The one with the fewest triangles that is wrong by less than a part of a pixel. The
    // error is a mean, and thin parts such as arms and heads are wrong by more.
    let pixel = max(length(center) - radius, 0.0) * view.detail * TOLERANCE;
    var level = 0u;
    while level < mesh.levels && mesh.errors[level] * scale < pixel {
        level++;
    }
    let first_bucket = mesh.first_bucket + level * mesh.bucket_count;
    for (var i = 0u; i < mesh.bucket_count; i++) {
        let bucket = buckets[first_bucket + i];
        // Cannot overflow: each range has room for all instances of its mesh.
        let n = atomicAdd(&draws[bucket.y].instance_count, 1u);
        visible[draws[bucket.y].first_instance + n] = vec2u(slot, bucket.x | lost << 22u);
    }
}

// Writes a list of the visible instances of each primitive, and how many there are.

struct Mesh {
    center: vec3f,
    radius: f32,
    first_bucket: u32,
    bucket_count: u32,
}

struct Draw {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> meshes: array<Mesh>;
@group(0) @binding(3) var<storage, read> bucket_materials: array<u32>;
@group(0) @binding(4) var<storage, read_write> draws: array<Draw>;
// The slot and the material of each visible instance.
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
    let center = place(instance, sectors[instance.sector], mesh.center, view.camera);
    let radius = mesh.radius * stretch(instance);
    for (var i = 0u; i < 5u; i++) {
        let plane = view.planes[i];
        if dot(plane.xyz, center) + plane.w < -radius {
            return;
        }
    }
    for (var i = 0u; i < mesh.bucket_count; i++) {
        let bucket = mesh.first_bucket + i;
        // Cannot overflow: each range has room for all instances of its mesh.
        let n = atomicAdd(&draws[bucket].instance_count, 1u);
        visible[draws[bucket].first_instance + n] = vec2u(slot, bucket_materials[bucket]);
    }
}

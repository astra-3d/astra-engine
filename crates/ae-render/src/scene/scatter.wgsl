// Copies changed instances to their slots.

// 17 words each: the slot, then the instance. A struct would be padded to 20.
@group(0) @binding(0) var<storage, read> changes: array<u32>;
@group(0) @binding(1) var<storage, read_write> instances: array<array<u32, 16>>;

@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
    // The buffer is bound at the size of this frame's changes.
    let count = arrayLength(&changes) / 17u;
    if id.x >= count {
        return;
    }
    let start = id.x * 17u;
    let slot = changes[start];
    for (var i = 0u; i < 16u; i++) {
        instances[slot][i] = changes[start + 1u + i];
    }
}

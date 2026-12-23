// Finds out whether the picture shows something in shallow water. Only then the light of the
// sun has to be gathered there. Needs `layout.wgsl`.

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var depth: texture_depth_2d;
// What draws and dispatches read if there is need.
@group(0) @binding(2) var<storage, read> wanted: array<u32, COUNT>;
@group(0) @binding(3) var<storage, read_write> arguments: array<u32, COUNT>;

// As in `caustics.rs`.
const COUNT = 24u;
// One pixel out of so many in each direction.
const APART = 8u;
// Further down or away, nobody sees it.
const DEEP = 30.0;
const FAR = 1500.0;

var<workgroup> is_seen: atomic<u32>;

@compute @workgroup_size(8, 8)
fn look(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) index: u32) {
    let size = textureDimensions(depth);
    let pixel = id.xy * APART + APART / 2u;
    if all(pixel < size) {
        let there = textureLoad(depth, pixel, 0);
        let ahead = water.near / max(there, 1e-9);
        let at = (vec2f(pixel) + 0.5) / vec2f(size);
        let way = water.corner_way + water.across_way * at.x + water.down_way * at.y;
        // Waves may be higher than the water at rest.
        let below = water.level - way.y * ahead;
        if ahead < FAR && below > -0.5 / water.high && below < DEEP {
            atomicStore(&is_seen, 1u);
        }
    }
    workgroupBarrier();
    if index == 0u && atomicLoad(&is_seen) == 1u {
        // Every group that finds something writes the same.
        for (var i = 0u; i < COUNT; i++) {
            arguments[i] = wanted[i];
        }
    }
}

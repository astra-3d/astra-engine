// Whether something is hidden, for the shaders that choose what to draw. `far.rs` explains it.
// They have a texture `far_depth`, which `far.wgsl` makes.

struct Behind {
    // From places relative to the camera to the picture that the depth is from.
    seen_by: mat4x4f,
    size: vec2f,
    // 0 if there is no depth to compare with.
    levels: u32,
    // 0 for what is drawn first, 1 for the rest.
    turn: u32,
}

// The smallest and the largest x / z of a ball in front of the eye.
fn ends_of(x: f32, z: f32, radius: f32) -> vec2f {
    let side = sqrt(max(x * x + z * z - radius * radius, 0.0));
    return vec2f(
        (side * x - radius * z) / (side * z + radius * x),
        (side * x + radius * z) / (side * z - radius * x),
    );
}

fn is_behind(behind: Behind, middle: vec3f, radius: f32) -> bool {
    if behind.levels == 0u {
        return false;
    }
    let rows = transpose(behind.seen_by);
    let place = vec4f(middle, 1.0);
    let ahead = dot(rows[3], place);
    let nearest = vec4f(middle - rows[3].xyz * radius, 1.0);
    let near = dot(rows[2], nearest);
    // The camera is in it, or nearly.
    if ahead - radius <= near * 1.01 {
        return false;
    }
    let depth = near / (ahead - radius);
    let wide = vec2f(length(rows[0].xyz), length(rows[1].xyz));
    let x = ends_of(dot(rows[0], place) / wide.x, ahead, radius) * wide.x;
    let y = ends_of(dot(rows[1], place) / wide.y, ahead, radius) * wide.y;
    let low = (vec2f(x.x, -y.y) * 0.5 + 0.5) * behind.size;
    let high = (vec2f(x.y, -y.x) * 0.5 + 0.5) * behind.size;
    if any(high < vec2f()) || any(low >= behind.size) {
        // The other picture did not show it.
        return false;
    }
    // Four texels to each side at most.
    let long = max(high.x - low.x, high.y - low.y);
    let level = min(u32(max(ceil(log2(max(long, 1.0) * 0.25)), 0.0)), behind.levels - 1u);
    let first = vec2u(max(low, vec2f())) >> vec2u(level + 1u);
    let last = vec2u(min(high, behind.size - 1.0)) >> vec2u(level + 1u);
    for (var j = first.y; j <= last.y; j++) {
        for (var i = first.x; i <= last.x; i++) {
            if textureLoad(far_depth, vec2u(i, j), level).x <= depth {
                return false;
            }
        }
    }
    return true;
}

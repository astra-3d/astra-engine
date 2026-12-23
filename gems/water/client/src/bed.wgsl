// How deep the sea is around the camera. Needs `layout.wgsl`, `surf.wgsl` and the bindings
// `water`, `bottom` and `bed`.

// The bed of the sea around the camera. `bottom.rs` has the same layout.
struct Bottom {
    first: vec2i,
    raise: f32,
    padding: f32,
    outside: vec4u,
    layers: array<u32, 81>,
    first_x: i32,
    first_z: i32,
    contact_mask: u32,
}

// Whether far from the eye the ground is only the smooth one. What is kept from frame to frame needs
// the same ground from everywhere.
override CONTACT_FADES = true;

struct Ground {
    depth: f32,
    // What waves feel of it, and how that changes along x and z.
    calm: f32,
    slope: vec2f,
    // Whether waves run to the shore from any of the points around.
    is_near: bool,
}

// `coast` of the shared crate.
struct Beach {
    coast: Coast,
    fitted: f32,
    // How the depth changes along x and z.
    slope: vec2f,
}

fn towards_of(point: vec4u) -> vec2f {
    return vec2f(unpack4x8snorm(point.w).xy);
}

// The same as `Bed` in the shared crate, bit for bit where that matters.
fn ground_at(rest: vec2f) -> Ground {
    let at = rest + water.corner + 512.0;
    let sector = floor(at / 1024.0);
    let cell = vec2i(sector) - bottom.first;
    var layer = 0u;
    if all(cell >= vec2i(0)) && all(cell < vec2i(9)) {
        layer = bottom.layers[cell.y * 9 + cell.x];
    }
    var a = bottom.outside;
    var b = a;
    var c = a;
    var d = a;
    var part = vec2f(0.0);
    if layer > 0u {
        let inside = (at - sector * 1024.0) / 8.0;
        let quad = min(floor(inside), vec2f(127.0));
        part = inside - quad;
        let first = vec2i(quad);
        a = textureLoad(bed, first, layer - 1u, 0);
        b = textureLoad(bed, first + vec2i(1, 0), layer - 1u, 0);
        c = textureLoad(bed, first + vec2i(0, 1), layer - 1u, 0);
        d = textureLoad(bed, first + vec2i(1, 1), layer - 1u, 0);
    }
    let found = mix(
        mix(vec3f(a.xyz), vec3f(b.xyz), part.x),
        mix(vec3f(c.xyz), vec3f(d.xyz), part.x),
        part.y,
    ) / 128.0;
    var ground: Ground;
    ground.depth = 256.0 - found.x + bottom.raise;
    ground.calm = max(found.y - 2.0 + bottom.raise, 0.0);
    if ground.calm > 0.0 {
        let n = vec4f(f32(a.y), f32(b.y), f32(c.y), f32(d.y));
        let bend = n.w - n.z - n.y + n.x;
        ground.slope = vec2f(n.y - n.x + bend * part.y, n.z - n.x + bend * part.x) / 1024.0;
    }
    ground.is_near = (a.w | b.w | c.w | d.w) != 0u;
    return ground;
}

// A point of the bed, counted from the lowest corner of the sector of the camera.
fn bed_point(at: vec2i) -> vec4u {
    let sector = vec2i(floor(vec2f(at) / 128.0));
    let cell = sector - bottom.first;
    if any(cell < vec2i(0)) || any(cell >= vec2i(9)) {
        return bottom.outside;
    }
    let layer = bottom.layers[cell.y * 9 + cell.x];
    if layer == 0u {
        return bottom.outside;
    }
    return textureLoad(bed, at - sector * 128, layer - 1u, 0);
}

// The same as `Bed::coast` in the shared crate: a parabola over the nine closest points.
fn beach_at(rest: vec2f) -> Beach {
    let at = (rest + water.corner + 512.0) / 8.0;
    let nearest = floor(at + 0.5);
    let off = at - nearest;
    let weights = array(0.5 * (0.5 - off) * (0.5 - off), 0.75 - off * off, 0.5 * (0.5 + off) * (0.5 + off));
    let more = array(off - 0.5, -2.0 * off, off + 0.5);
    var sums = vec4f(0.0);
    var slope = vec2f(0.0);
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 3; i++) {
            let point = bed_point(vec2i(nearest) + vec2i(i, j) - 1);
            // Copies, because shaders can only count through variables.
            var w = weights;
            var m = more;
            // Heights are relative to the water here, as large numbers would lose their end.
            let height = f32(point.x) - 32768.0;
            sums += vec4f(height, f32(point.z), towards_of(point)) * (w[i].x * w[j].y);
            slope += vec2f(m[i].x * w[j].y, w[i].x * m[j].y) * height;
        }
    }
    var depth = bottom.raise - sums.x / 128.0;
    var fitted = 0.0;
    // Only contact follows the detailed triangles. Propagation uses the smooth slope.
    if bottom.contact_mask != 0u && abs(depth) < 4.0 && (!CONTACT_FADES || dot(rest, rest) < 57600.0) {
        let tile = vec2i(floor(at / 32.0));
        let cell = tile - vec2i(bottom.first_x, bottom.first_z);
        let bit = u32(cell.y * 3 + cell.x);
        let is_known = all(cell >= vec2i(0)) && all(cell < vec2i(3));
        if is_known && (bottom.contact_mask & (1u << bit)) != 0u {
            let ring = (tile + 3) % 3;
            let inside = (at - vec2f(tile) * 32.0) * 4.0;
            let uv = fract(inside);
            let h = (vec4f(textureLoad(bed, vec2i(inside), 81 + ring.x + 3 * ring.y, 0)) - 32768.0) / 128.0;
            let delta = select(vec2f(h.w - h.z, h.z - h.x), vec2f(h.y - h.x, h.w - h.y), uv.x > uv.y);
            fitted = (1.0 - smoothstep(2.5, 4.0, abs(depth))) * select(1.0, 1.0 - smoothstep(120.0, 240.0, length(rest)), CONTACT_FADES);
            depth = mix(depth, bottom.raise - h.x - dot(delta, uv), fitted);
        }
    }
    let grade = dot(slope, sums.zw) / (1024.0 * max(min(length(sums.zw), 1.0), 1e-3));
    return Beach(Coast(depth, sums.y / 128.0 - 32.0, sums.zw, grade), fitted, slope / -1024.0);
}

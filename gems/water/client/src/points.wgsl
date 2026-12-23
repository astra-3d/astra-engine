// Moves the points of the grid with the waves. Every point is computed once here, and not each
// time that a triangle needs it. Needs `moved.wgsl`.

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var<storage, read> waves: array<Wave>;
@group(0) @binding(2) var<storage, read> squares: array<Square>;
@group(0) @binding(3) var<storage, read_write> points: array<Point>;
@group(0) @binding(4) var<storage, read> bottom: Bottom;
@group(0) @binding(5) var bed: texture_2d_array<u32>;

// The bed of the sea around the camera. `bottom.rs` has the same layout.
struct Bottom {
    first: vec2i,
    raise: f32,
    padding: f32,
    outside: vec4u,
    layers: array<u32, 81>,
}

struct Ground {
    depth: f32,
    // What waves feel of it, and how that changes along x and z.
    calm: f32,
    slope: vec2f,
    time: f32,
    towards: vec2f,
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
    ground.time = found.z;
    ground.towards = mix(
        mix(towards_of(a), towards_of(b), part.x),
        mix(towards_of(c), towards_of(d), part.x),
        part.y,
    );
    return ground;
}

@compute @workgroup_size(64)
fn move_points(@builtin(global_invocation_id) id: vec3u) {
    let square_index = id.x / (SIDE * SIDE);
    let index = id.x % (SIDE * SIDE);
    if square_index >= water.square_count {
        return;
    }
    let rest = at_rest(squares[square_index], index);

    // A wave needs at least two points. It goes by the distance and not by the level, so that
    // nothing jumps.
    let away = length(vec3f(rest.x, water.level, rest.y));
    let least = max(min(away / 54.0, away * sqrt(away) / water.root), 0.5) * 2.0;
    let ahead = normalize(rest + vec2f(1e-6, 0.0));
    let foot = footprint(away, max(abs(water.level) / away, 0.04));
    let near = near_part(away);
    let ground = ground_at(rest);
    let moved = move_by_waves(Still(rest, least, foot, ahead, near, ground.calm, 1e6, ground.slope));
    // No trough goes down to the ground.
    let height = max(moved.height, -0.9 * ground.calm) + wash(ground.depth, ground.time);
    let round_away = max(length(rest) - FLAT, 0.0);
    let scale = water.foam_scale;
    points[id.x] = Point(
        vec3f(
            rest.x + moved.aside.x,
            water.level + height - round_away * round_away / (2.0 * EARTH),
            rest.y + moved.aside.y,
        ),
        pack2x16float(slope_of(moved)),
        pack2x16float(moved.shown),
        pack2x16float(vec2f(height, 0.0)),
        pack2x16float(moved.push.xy * scale),
        pack2x16float(1.0 - moved.push.zw * scale * scale),
        pack2x16float(vec2f(ground.depth, ground.time)),
        pack2x16snorm(ground.towards),
    );
}

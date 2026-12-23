// Moves the points of the grid with the waves. Every point is computed once here, and not each
// time that a triangle needs it. Needs `moved.wgsl` and `surf.wgsl`.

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
    // Whether waves run to the shore from any of the points around.
    is_near: bool,
}

// `coast` of the shared crate.
struct Beach {
    coast: Coast,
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
    return Beach(
        Coast(bottom.raise - sums.x / 128.0, sums.y / 128.0 - 32.0, sums.zw),
        slope / -1024.0,
    );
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
    var height = max(moved.height, -0.9 * ground.calm);
    var aside = moved.aside;
    var slope = slope_of(moved);
    var coast = Coast(ground.depth, 0.0, vec2f(0.0));
    var traits: array<vec2u, 4>;
    var remains = vec3f(1.0, 1.0, 0.0);
    if ground.is_near {
        let beach = beach_at(rest);
        if has_surf(beach.coast) {
            coast = beach.coast;
            let apart = 0.5 * least;
            let last = last_wave(coast);
            let shoal = shoal_at(coast);
            var fronts: array<Front, FRONTS>;
            for (var i = 0; i < FRONTS; i++) {
                let number = last + 1.0 - f32(i);
                let here = traits_of(bends_of(rest + water.corner, number), shoal, apart);
                fronts[i] = front_of(here, number, shoal.to_go, shoal.speed, shoal.depth, -coast.depth, apart);
                traits[slot_of(number)] = packed_traits(here);
            }
            let lifted = lift(coast, &fronts, height, 0.0);
            remains = remains_of(coast, &fronts);
            let to_shore = normalize(coast.towards);
            height = lifted.height;
            aside += to_shore * lifted.aside;
            slope += to_shore * surf_slope(coast, &fronts, apart) * (1.0 - close_look(coast.depth));
            slope = mix(slope, -beach.slope, lifted.sheet);
            height = on_ground(coast, &fronts, height);
        }
    }
    let round_away = max(length(rest) - FLAT, 0.0);
    let scale = water.foam_scale;
    points[id.x] = Point(
        vec3f(
            rest.x + aside.x,
            water.level + height - round_away * round_away / (2.0 * EARTH),
            rest.y + aside.y,
        ),
        pack2x16float(slope),
        pack2x16float(moved.shown),
        pack2x16float(vec2f(height, 0.0)),
        pack2x16float(moved.push.xy * scale),
        pack2x16float(1.0 - moved.push.zw * scale * scale),
        pack2x16float(vec2f(coast.depth, 0.0)),
        pack2x16snorm(coast.towards),
        coast.time,
        traits,
        pack2x16unorm(remains.xy),
        remains.z,
    );
}

// Sand stays wet for a while after the water has left it, and that is drawn as water without
// any depth. So the points stay on the ground as far up as waves reach, and dive under it there.
fn on_ground(coast: Coast, fronts: ptr<function, array<Front, FRONTS>>, height: f32) -> f32 {
    let ground = -coast.depth;
    if ground < -0.4 {
        return height;
    }
    var highest = 0.0;
    for (var i = 0; i < FRONTS; i++) {
        highest = max(highest, fronts[i].climbs);
    }
    if ground < highest + 0.05 {
        return max(height, ground);
    }
    return ground - 0.6;
}

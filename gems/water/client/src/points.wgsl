// Moves the points of the grid with the waves. Every point is computed once here, and not each
// time that a triangle needs it. Needs `layout.wgsl`.

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var<storage, read> waves: array<Wave>;
@group(0) @binding(2) var<storage, read> squares: array<Square>;
@group(0) @binding(3) var<storage, read_write> points: array<Point>;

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
    let least = max(min(away / 64.0, away * sqrt(away) / water.root), 0.5) * 2.0;
    let ahead = normalize(rest + vec2f(1e-6, 0.0));
    let foot = footprint(away, max(abs(water.level) / away, 0.04));
    let near = near_part(away);
    let side = vec2f(-water.wind.y, water.wind.x);
    var moved = vec2f(0.0);
    var slope = vec2f(0.0);
    var stretch = vec3f(0.0);
    var shown = vec2f(0.0);
    var height = 0.0;
    var push = vec4f(0.0);
    for (var i = 0u; i < water.count; i++) {
        let wave = waves[i];
        if wave.size <= least {
            break;
        }
        let turn = dot(wave.times, rest) + wave.turn;
        let angle = (turn - round(turn)) * TURN;
        let part = smoothstep(least, least * 2.0, wave.size);
        let up = wave.height * cos(angle) * part;
        let aside = sin(angle) * part;
        height += up;
        moved -= wave.aside * aside;
        // The light of short waves comes from their picture, except close to the camera.
        var lit = near;
        // A pixel sees the average around it, so waves fade out that are smaller.
        let blur = vec2f(dot(wave.times, ahead) * foot.x, dot(wave.times, across_of(ahead)) * foot.y);
        let kept = exp(-0.125 * TURN * TURN * dot(blur, blur));
        let together = dot(wave.aside, wave.times) * TURN * part * kept;
        let lasting = 1.0 / (1.0 + wave.late * wave.late);
        push += vec4f(
            together * cos(angle),
            together * (cos(angle) - wave.late * sin(angle)) * lasting,
            together * together * 0.5 * vec2f(1.0, lasting),
        );
        if i < water.long_count {
            lit = kept;
            let steep = vec2f(dot(wave.times, water.wind), dot(wave.times, side)) * (TURN * wave.height * part * lit);
            shown += 0.5 * steep * steep;
        }
        if lit > 0.0 {
            let number = wave.times * TURN;
            slope -= number * (wave.height * aside * lit);
            let push = wave.aside * (cos(angle) * part * lit);
            stretch -= vec3f(push * number, push.x * number.y);
        }
    }
    let round_away = max(length(rest) - FLAT, 0.0);
    let along_x = vec3f(1.0 + stretch.x, slope.x, stretch.z);
    let along_z = vec3f(stretch.z, slope.y, 1.0 + stretch.y);
    let normal = cross(along_z, along_x);
    let scale = water.foam_scale;
    points[id.x] = Point(
        vec3f(
            rest.x + moved.x,
            water.level + height - round_away * round_away / (2.0 * EARTH),
            rest.y + moved.y,
        ),
        pack2x16float(-normal.xz / max(normal.y, 0.05)),
        pack2x16float(shown),
        pack2x16float(vec2f(height, 0.0)),
        pack2x16float(push.xy * scale),
        pack2x16float(1.0 - push.zw * scale * scale),
    );
}

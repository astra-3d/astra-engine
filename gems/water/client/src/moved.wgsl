// What the waves do to a point of the water. Needs `layout.wgsl`, `shallow.wgsl` and a list `waves`.

struct Still {
    // Where the water is at rest, relative to the camera.
    rest: vec2f,
    // Shorter waves cannot be shown by the points around it.
    least: f32,
    // The size of a pixel, and the way from the camera.
    foot: vec2f,
    ahead: vec2f,
    // How much of the light of short waves comes from the points.
    near: f32,
    // See `held`.
    calm: f32,
    reach: f32,
    // How `calm` changes along x and z.
    ground: vec2f,
}

struct Moved {
    aside: vec2f,
    height: f32,
    slope: vec2f,
    // The part of the roughness that is in `slope`.
    shown: vec2f,
    stretch: vec3f,
    // How much water is pushed together, and the variance of that.
    push: vec4f,
}

fn move_by_waves(still: Still) -> Moved {
    let side = across_of(water.wind);
    var out: Moved;
    for (var i = 0u; i < water.count; i++) {
        let wave = waves[i];
        if wave.size <= still.least {
            break;
        }
        let turn = dot(wave.times, still.rest) + wave.turn;
        let angle = (turn - round(turn)) * TURN;
        let feels = TURN / wave.size;
        let shown_part = smoothstep(still.least, still.least * 2.0, wave.size);
        let part = shown_part * held(feels, still.calm, still.reach);
        let up = wave.height * cos(angle) * part;
        let aside = sin(angle) * part;
        out.height += up;
        out.aside -= wave.aside * aside;
        // The light of short waves comes from their picture, except close to the camera.
        var lit = still.near;
        // A pixel sees the average around it, so waves fade out that are smaller.
        let blur = vec2f(dot(wave.times, still.ahead) * still.foot.x, dot(wave.times, across_of(still.ahead)) * still.foot.y);
        let kept = exp(-0.125 * TURN * TURN * dot(blur, blur));
        let together = dot(wave.aside, wave.times) * TURN * part * kept;
        let lasting = 1.0 / (1.0 + wave.late * wave.late);
        out.push += vec4f(
            together * cos(angle),
            together * (cos(angle) - wave.late * sin(angle)) * lasting,
            together * together * 0.5 * vec2f(1.0, lasting),
        );
        if i < water.long_count {
            lit = kept;
            let steep = vec2f(dot(wave.times, water.wind), dot(wave.times, side)) * (TURN * wave.height * part * lit);
            out.shown += 0.5 * steep * steep;
        }
        if lit > 0.0 {
            let number = wave.times * TURN;
            out.slope -= number * (wave.height * aside * lit);
            // Waves also go up the slope of the ground.
            out.slope += still.ground * (wave.height * cos(angle) * shown_part * lit * held_more(feels, still.calm, still.reach));
            let push = wave.aside * (cos(angle) * part * lit);
            out.stretch -= vec3f(push * number, push.x * number.y);
        }
    }
    return out;
}

// The slope of the water as it is now, for places and not for water at rest.
fn slope_of(moved: Moved) -> vec2f {
    let along_x = vec3f(1.0 + moved.stretch.x, moved.slope.x, moved.stretch.z);
    let along_z = vec3f(moved.stretch.z, moved.slope.y, 1.0 + moved.stretch.y);
    let normal = cross(along_z, along_x);
    return -normal.xz / max(normal.y, 0.05);
}

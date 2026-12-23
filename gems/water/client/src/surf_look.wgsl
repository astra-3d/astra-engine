// What a pixel shows of the waves that run to the shore. Needs `surf.wgsl`.

struct Surf {
    // How it goes up along x and z.
    slope: vec2f,
    // The chance of foam that is new, and that is left.
    fresh: f32,
    left: f32,
    // Bubbles and sand in the water.
    air: f32,
    // From where the pattern on the water has come, in metres.
    from_place: vec2f,
    // A few bubbles left on sand by the receding water.
    line: f32,
    // How thick the water is on the beach, and how wet the sand is without it.
    film: f32,
    wet: f32,
    // How much of this place is in the thin water on the beach.
    sheet: f32,
    // Foam churned up at contact, still attached to the film.
    impact: f32,
    // Whether waves can break here at all.
    is_near: bool,
}

const NO_SURF = Surf(vec2f(0.0), 0.0, 0.0, 0.0, vec2f(0.0), 0.0, 1.0, 0.0, 0.0, 0.0, false);

// How much foam to show where a wave ends before water behind it. Such an edge would jump from
// pixel to pixel, so foam gets thinner in the last one. `facing` is 0 at the edge. Beyond it, the grid
// still shows a front that is less steep than the real one, and that has its foam.
fn rim_of(facing: f32) -> f32 {
    return smoothstep(-0.5, 1.5, abs(facing) / max(fwidth(facing), 1e-5));
}

// What waves do to a pixel. The water is asked for at three places: here, and a little before and
// behind, which gives its slope.
struct Seen {
    height: vec3f,
    aside: vec3f,
    // The surface of the thin water on the beach.
    sheet: f32,
    fresh: f32,
    // Foam on the leading edge, in the sheet and just behind the ebb.
    wash: f32,
    lace: f32,
    line: f32,
    wet: f32,
    impact: f32,
}

struct Pixel {
    to_go: f32,
    speed: f32,
    // See `piled_depth`.
    depth: f32,
    // The height of the ground.
    ground: f32,
    // The number of the wave that comes, and how close places are that differ, in metres.
    coming: f32,
    apart: f32,
    // On the beach the face must be as wide as on the grid.
    front_apart: f32,
    grade: f32,
}

// The wave in a slot.
fn number_in(coming: f32, slot: u32) -> f32 {
    return coming - f32((u32(coming + 800.0) - slot) & 3u);
}

// Adds a wave, as far as `part` says. This is `lift_of` of `surf.wgsl` for three places at once.
fn add_wave(before: Seen, here: Pixel, front: Front, part: f32) -> Seen {
    var out = before;
    let since = front.age * here.speed + vec3f(0.0, 0.5, -0.5) * here.apart;
    let is_before = since < vec3f(0.0);
    let x = since / select(vec3f(front.behind), vec3f(front.before), is_before);
    let y = 1.0 / (1.0 + x * x);
    let shape = y * mix(y, select(sqrt(y), y, is_before), front.broken);
    let mean = (front.before + front.behind) * 0.78 / (here.speed * BEAT) * (1.0 - 0.8 * front.broken);
    let lip = front.curl * part * part * shape * shape;
    out.height += front.height * (part * (shape - mean) + lip * (part * shape - 0.75));
    out.aside += front.lean * part * part * shape * shape * (1.0 + front.curl * (part * shape - 0.65));
    // White water falls down the front from the crest, and more of it the longer it goes on.
    // Even a fully broken wave must stop making foam when its crest has gone.
    let edge = mix(0.85, 0.14, front.broken);
    let old = max(front.age, 0.0);
    let young = 1.0 / (1.0 + old * old * 1.45);
    let breaks = smoothstep(edge, edge + 0.51, shape.x * young);
    // Concentrate new foam on the collapsing face, leaving the back
    // translucent enough for the older threads to show.
    let compression = 0.83 - 0.57 * smoothstep(0.0, 0.95, old);
    out.fresh = max(out.fresh, part * breaks * front.broken * compression);
    return out;
}

// Adds a wave where its water runs up the beach and back.
fn add_wash(before: Seen, here: Pixel, traits: vec4f, slot: u32) -> Seen {
    let number = number_in(here.coming, slot);
    let front = front_of(traits, number, here.to_go, here.speed, here.depth, here.ground, here.front_apart, here.grade);
    if front.age < -5.8 && front.landed <= 0.0 {
        return before;
    }
    let kept = smoothstep(-5.8, -4.4, front.age) * (1.0 - smoothstep(9.5, 13.5, front.age));
    var out = before;
    if kept > 0.0 {
        out = add_wave(before, here, front, kept);
    }
    if front.landed <= 0.0 {
        return out;
    }
    let inside = climbed(front) - here.ground;
    out.sheet = max(out.sheet, sheet_of(front, inside));
    if here.ground >= front.climbs || front.climbs <= 0.0 {
        return out;
    }
    let times = wash_times(front, here.ground);
    let since = times.x;
    let dry = max(times.y, 0.0);
    let reached = smoothstep(0.0, 0.03 + 0.25 * front.climbs, front.climbs - here.ground);
    out.wet = max(out.wet, reached * smoothstep(0.0, 0.12, since) / (1.0 + dry * dry * 0.085));
    let strong = saturate(front.climbs * 5.0) * smoothstep(0.0, 0.2, front.landed);
    // Most of the displaced water rolls forward on the surface. Its wake
    // follows the time the wet edge reached this point, even over uneven sand.
    let arrived = select(since, front.age + LEAD, here.ground < 0.0);
    let roll = smoothstep(0.0, 0.18, arrived) * (1.0 - smoothstep(0.45, 1.1, arrived));
    let near = smoothstep(-0.46, -0.1, here.ground) * (1.0 - smoothstep(0.06, 0.29, here.ground));
    out.impact = max(out.impact, strong * roll * near * front.broken * (1.0 - smoothstep(0.9, 1.55, front.landed)));
    let runs = 1.0 - smoothstep(0.55 * front.up, 1.12 * front.up, front.landed);
    let head = 1.0 - smoothstep(0.01, 0.05 + 0.18 * front.climbs, abs(inside));
    out.wash = max(out.wash, head * runs * strong * smoothstep(-0.1, 0.12, since));
    let lace = smoothstep(0.0, 0.25, since) / (1.0 + 0.18 * since * since);
    out.lace = max(out.lace, strong * lace);
    // Bubbles stranded by the ebb pop well before the next wave.
    let stranded = smoothstep(-0.22, 0.0, times.y) * (1.0 - smoothstep(0.0, 1.2, dry));
    out.line = max(out.line, 0.18 * reached * strong * stranded);
    return out;
}

// The four `traits` are those of the waves in the slots, and `remains` what they leave behind.
// `wide` is how long a pixel is in metres, and `patch_here` a number from 0 to 1 that is another one
// every few metres.
fn surf_at(coast: Coast, traits_0: vec4f, traits_1: vec4f, traits_2: vec4f, traits_3: vec4f, remains: vec3f, wide: f32, grid: f32, patch_here: f32, sea: f32) -> Surf {
    let close = close_look(coast.depth);
    if close <= 0.0 || !has_surf(coast) {
        return NO_SURF;
    }
    let pixel = Pixel(
        still_to_go(coast),
        surf_speed(coast.depth),
        piled_depth(coast),
        -coast.depth,
        last_wave(coast) + 1.0,
        max(wide, 0.06),
        max(max(wide, 0.06), grid * (1.0 - smoothstep(0.5, 0.9, coast.depth))),
        coast.grade,
    );
    var out = NO_SURF;
    var seen = Seen(vec3f(sea), vec3f(0.0), -9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    if coast.depth < 0.5 {
        seen = add_wash(seen, pixel, traits_0, 0u);
        seen = add_wash(seen, pixel, traits_1, 1u);
        seen = add_wash(seen, pixel, traits_2, 2u);
        seen = add_wash(seen, pixel, traits_3, 3u);
        // As in `lift`.
        let sheet = seen.sheet + pixel.ground;
        let part = saturate(0.5 + 0.5 * (vec3f(sheet) - seen.height) / 0.03);
        seen.height = mix(seen.height, vec3f(sheet), part) + 0.03 * part * (1.0 - part);
        out.sheet = part.x;
    } else {
        // Far before and behind its crest a wave is nearly level, so the one with the closest
        // crest is enough. Half way between two crests, neither counts.
        let numbers = vec4f(number_in(pixel.coming, 0u), number_in(pixel.coming, 1u), number_in(pixel.coming, 2u), number_in(pixel.coming, 3u));
        let ages = (water.time / BEAT - numbers) * BEAT + vec4f(traits_0.x, traits_1.x, traits_2.x, traits_3.x) + pixel.to_go;
        let off = abs(ages - 0.7);
        let pairs = min(off.xy, off.zw);
        let least = min(pairs.x, pairs.y);
        let is_it = off <= vec4f(least);
        // The second one is the closest of the others.
        let others = select(off, vec4f(99.0), is_it);
        let next = min(min(others.x, others.y), min(others.z, others.w));
        let part = (1.0 - smoothstep(2.6, 3.8, least)) * smoothstep(0.0, 0.8, next - least);
        if part > 0.0 {
            var traits = traits_0;
            traits = select(traits, traits_1, is_it.y);
            traits = select(traits, traits_2, is_it.z);
            traits = select(traits, traits_3, is_it.w);
            let number = dot(select(vec4f(0.0), numbers, is_it), vec4f(1.0));
            seen = add_wave(seen, pixel, front_of(traits, number, pixel.to_go, pixel.speed, pixel.depth, pixel.ground, pixel.front_apart, pixel.grade), part);
        }
    }

    let ahead = normalize(coast.towards);
    let way = max(pixel.apart + seen.aside.z - seen.aside.y, 0.25 * pixel.apart);
    out.slope = ahead * clamp((seen.height.z - seen.height.y) / way, -2.5, 2.5) * close;
    out.is_near = true;
    out.fresh = seen.fresh * close;
    // Foam does not get old equally fast everywhere, which gives it ragged ends and holes.
    out.left = (1.0 - pow(max(remains.x, 0.01), 1.6 - 1.2 * patch_here * patch_here)) * close;
    // The holes in the foam of a wave that breaks are full of bubbles too, and not dark.
    out.air = max(1.0 - remains.y, saturate(seen.fresh * 2.0)) * close;
    // The oblique part of the incoming wind shears the wash across the slope.
    let drift = water.wind - dot(water.wind, ahead) * ahead;
    out.from_place = -(ahead + 0.12 * drift) * remains.z;
    out.wet = seen.wet;
    if coast.depth < 0.5 {
        out.film = seen.height.x - pixel.ground;
        let beach = 1.0 - smoothstep(0.0, 0.5, coast.depth);
        out.fresh = max(out.fresh * (1.0 - 0.5 * beach), 0.96 * seen.wash * beach);
        out.left = max(out.left * (1.0 - 0.55 * beach), 0.85 * seen.lace * beach);
        out.line = seen.line * beach;
        out.impact = seen.impact;
        // Wet sand ahead of the wash cannot reflect a crest below it.
        out.slope *= smoothstep(0.0, 0.025, out.film);
    }
    return out;
}

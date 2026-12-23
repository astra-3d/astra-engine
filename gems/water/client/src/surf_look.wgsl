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
    // The chance of foam that lies on the sand.
    line: f32,
    // How thick the water is on the beach, and how wet the sand is without it.
    film: f32,
    wet: f32,
    // How much of this place is in the thin water on the beach.
    sheet: f32,
    // Whether waves can break here at all.
    is_near: bool,
}

const NO_SURF = Surf(vec2f(0.0), 0.0, 0.0, 0.0, vec2f(0.0), 0.0, 1.0, 0.0, 0.0, false);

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
    line: f32,
    wet: f32,
    // The notches in the edge of the water, in metres of height, and the sum of their weights.
    notched: vec2f,
}

struct Pixel {
    to_go: f32,
    speed: f32,
    // See `piled_depth`.
    depth: f32,
    // The height of the ground, and how much of this place belongs to the beach.
    ground: f32,
    on_beach: f32,
    // The number of the wave that comes, and how close places are that differ, in metres.
    coming: f32,
    apart: f32,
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
    out.height += front.height * part * (shape - mean);
    out.aside += front.lean * part * part * shape * shape;
    // White water falls down the front from the crest, and more of it the longer it goes on.
    let edge = 1.0 - front.broken * 1.02;
    let old = max(front.age, 0.0);
    let young = 1.0 / (1.0 + old * old * 0.6);
    out.fresh = max(out.fresh, part * smoothstep(edge - 0.1, edge + 0.25, shape.x * (0.4 + 0.6 * young)) * front.broken * step(-front.before * 2.5, since.x));
    return out;
}

// How far the edge of the water on the beach stays behind, from 0 to 1. Water runs up in tongues,
// round ahead and with sharp notches between them, and each wave has others. `place` is in the
// sector, and `wide` how long a pixel is in metres.
fn notches(place: vec2f, number: f32, wide: f32) -> f32 {
    let shown = 1.0 - smoothstep(vec2f(1.2, 0.4), vec2f(4.0, 1.4), vec2f(wide));
    if shown.x <= 0.0 {
        return 0.4;
    }
    let wave = u32(number + 800.0) % 400u;
    let turn = TURN * vec2f(chance_of(wave, 4u), chance_of(wave, 5u));
    let at = place * (TURN / 1024.0);
    let bend = vec2f(sin(dot(at, vec2f(43.0, -31.0)) + turn.x), sin(dot(at, vec2f(29.0, 47.0)) + turn.y));
    let large = abs(sin(vec2f(dot(at, vec2f(61.0, 23.0)), dot(at, vec2f(-26.0, 67.0))) + turn + 1.3 * bend));
    let small = abs(sin(vec2f(dot(at, vec2f(211.0, 97.0)), dot(at, vec2f(-103.0, 229.0))) + turn.yx + 2.1 * bend.yx));
    let out = 1.0 - 0.5 * vec2f(large.x + large.y, small.x + small.y);
    return mix(0.4, 0.72 * out.x + 0.28 * mix(0.36, out.y, shown.y), shown.x);
}

// Adds a wave where its water runs up the beach and back.
fn add_wash(before: Seen, here: Pixel, traits: vec4f, slot: u32, place: vec2f) -> Seen {
    let front = front_of(traits, number_in(here.coming, slot), here.to_go, here.speed, here.depth, here.apart);
    if front.age < -5.8 && front.landed <= 0.0 {
        return before;
    }
    let kept = smoothstep(-5.8, -4.4, front.age) * (1.0 - smoothstep(9.5, 13.5, front.age));
    var out = add_wave(before, here, front, kept);
    // The water is lower at the edge in the notches. Between two waves, those of one turn into those
    // of the next while the water is on its way back.
    let from_edge = (front.landed - 3.1) / 3.0;
    let weight = exp(-from_edge * from_edge);
    var ground = here.ground;
    if weight > 0.0005 || front.landed > 0.0 {
        let notch = 0.45 * front.climbs * notches(place, number_in(here.coming, slot), here.apart);
        out.notched += weight * vec2f(notch, 1.0);
        ground += notch;
    }
    if front.landed <= 0.0 {
        return out;
    }
    let inside = climbed(front) - ground;
    out.sheet = max(out.sheet, sheet_of(front, inside));
    let strong = saturate(front.climbs * 5.0);
    if inside > 0.0 {
        // A rim of foam runs ahead, and lace follows it.
        let rim = 1.0 - smoothstep(0.02, 0.10 + 0.12 * front.climbs, inside);
        let runs = 1.0 - smoothstep(0.8 * front.up, 1.6 * front.up, front.landed);
        out.fresh = max(out.fresh, rim * runs * strong * here.on_beach);
        // At its furthest line the sand is hardly wet, as when the water has gone.
        out.wet = max(out.wet, smoothstep(0.0, 0.03 + 0.25 * front.climbs, front.climbs - ground));
    } else if ground < front.climbs {
        // The water has been here, and has left again.
        let left_at = front.up + front.up * 1.45 * sqrt(max(1.0 - ground / front.climbs, 0.0));
        let dry = max(front.landed - left_at, 0.0);
        out.wet = max(out.wet, smoothstep(0.0, 0.03 + 0.25 * front.climbs, front.climbs - ground) / (1.0 + dry * dry * 0.02));
    }
    // A line of bubbles stays where it turned back.
    if front.landed > front.up * 0.8 {
        let off = (ground - front.climbs * 0.97) / (0.006 + 0.014 * front.climbs);
        let line = exp(-off * off) * strong / (1.0 + max(front.landed - front.up, 0.0) * 0.35);
        out.line = max(out.line, 0.45 * line);
    }
    return out;
}

// The four `traits` are those of the waves in the slots, and `remains` what they leave behind.
// `wide` is how long a pixel is in metres, and `patch_here` a number from 0 to 1 that is another one
// every few metres.
fn surf_at(coast: Coast, traits_0: vec4f, traits_1: vec4f, traits_2: vec4f, traits_3: vec4f, remains: vec3f, wide: f32, patch_here: f32, place: vec2f) -> Surf {
    let close = close_look(coast.depth);
    if close <= 0.0 || !has_surf(coast) {
        return NO_SURF;
    }
    let pixel = Pixel(
        still_to_go(coast),
        surf_speed(coast.depth),
        piled_depth(coast),
        -coast.depth,
        1.0 - smoothstep(0.0, 0.9, coast.depth),
        last_wave(coast) + 1.0,
        max(wide, 0.06),
    );
    var out = NO_SURF;
    var seen = Seen(vec3f(0.0), vec3f(0.0), -9.0, 0.0, 0.0, 0.0, vec2f(0.0, 1e-6));
    if coast.depth < 0.5 {
        seen = add_wash(seen, pixel, traits_0, 0u, place);
        seen = add_wash(seen, pixel, traits_1, 1u, place);
        seen = add_wash(seen, pixel, traits_2, 2u, place);
        seen = add_wash(seen, pixel, traits_3, 3u, place);
        seen.height -= 0.9 * seen.notched.x / seen.notched.y * pixel.on_beach;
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
            seen = add_wave(seen, pixel, front_of(traits, number, pixel.to_go, pixel.speed, pixel.depth, pixel.apart), part);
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
    out.from_place = -ahead * remains.z;
    out.line = seen.line;
    out.wet = seen.wet;
    if coast.depth < 0.5 {
        let climbs = vec4f(traits_0.w, traits_1.w, traits_2.w, traits_3.w);
        out.film = seen.height.x - pixel.ground;
        // The edge is white, and behind it foam opens.
        let rim = 1.0 - smoothstep(0.03, 0.03 + 0.35 * max(max(climbs.x, climbs.y), max(climbs.z, climbs.w)), out.film);
        out.fresh *= mix(1.0, 0.62 + 0.38 * rim, pixel.on_beach);
        let covered_by = smoothstep(0.0, 0.012, out.film);
        out.fresh *= covered_by;
        out.left = max(out.left * covered_by, out.line);
    }
    return out;
}

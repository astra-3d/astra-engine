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
}

const NO_SURF = Surf(vec2f(0.0), 0.0, 0.0, 0.0, vec2f(0.0), 0.0, 1.0, 0.0, 0.0);

// How much foam to show where a wave ends before water behind it. Such an edge would jump from
// pixel to pixel, so foam gets thinner in the last one. `facing` is 0 at the edge.
fn rim_of(facing: f32) -> f32 {
    return smoothstep(-0.5, 1.5, facing / max(fwidth(facing), 1e-5));
}

// `slots` are the bends of the waves, `wide` how long a pixel is in metres, and `patch_here` a number from 0
// to 1 that is another one every few metres.
fn surf_at(coast: Coast, slots: array<vec4f, FRONTS>, wide: f32, patch_here: f32) -> Surf {
    let close = close_look(coast.depth);
    if close <= 0.0 || !has_surf(coast) {
        return NO_SURF;
    }
    var out = NO_SURF;
    let ahead = normalize(coast.towards);
    let apart = max(wide, 0.06);
    var fronts = fronts_from(coast, slots, apart);
    let speed = surf_speed(coast.depth);
    let here = lift(coast, &fronts, 0.0, 0.0);
    out.sheet = here.sheet;
    out.slope = ahead * clamp(surf_slope(coast, &fronts, apart), -2.5, 2.5) * close;
    var bare = 1.0;
    var clear = 1.0;
    var carried = 0.0;
    let ground = -coast.depth;
    // Foam does not get old equally fast everywhere, which gives it ragged ends and holes.
    let hurry = 0.35 + 1.5 * patch_here * patch_here;
    let on_beach = 1.0 - smoothstep(0.0, 0.9, coast.depth);
    for (var i = 0; i < FRONTS; i++) {
        let front = fronts[i];
        let since = front.age * speed;
        let shape = shape_of(front, since);
        // White water falls down the front from the crest, and more of it the longer it goes on.
        let edge = 1.0 - front.broken * 1.02;
        let old = max(front.age, 0.0) * hurry;
        let young = 1.0 / (1.0 + old * old * 0.8);
        out.fresh = max(out.fresh, smoothstep(edge - 0.1, edge + 0.25, shape * (0.4 + 0.6 * young)) * front.broken * step(-front.before * 2.5, since));
        // What it leaves behind gets thinner.
        let passed = smoothstep(-0.3, 0.5, front.age);
        bare *= 1.0 - 0.62 * front.broken * passed / (1.0 + old * old * 0.05);
        clear *= 1.0 - 0.75 * front.broken * passed / (1.0 + old * old * 0.02);
        // Water goes along with the front, and slowly back.
        let ebb = 1.0 - smoothstep(1.0, 9.0, front.age);
        carried += front.height * (0.5 + 1.3 * front.broken) * smoothstep(-0.8, 1.6, front.age) * ebb * (1.0 - on_beach);

        // On the beach.
        if on_beach > 0.0 && front.landed > 0.0 {
            let edge_now = climbed(front);
            let inside = edge_now - ground;
            carried += max(edge_now, 0.0) * 9.0 * on_beach * (1.0 - smoothstep(5.0, 9.0, front.landed));
            let strong = saturate(front.climbs * 5.0);
            if inside > 0.0 {
                // A rim of foam runs ahead, and lace follows it.
                let rim = 1.0 - smoothstep(0.02, 0.10 + 0.12 * front.climbs, inside);
                let runs = 1.0 - smoothstep(0.8 * front.up, 1.6 * front.up, front.landed);
                out.fresh = max(out.fresh, rim * runs * strong * (1.0 - smoothstep(0.0, 0.9, coast.depth)));
                bare *= 1.0 - strong * 0.75 * on_beach / (1.0 + front.landed * front.landed * 0.08 * hurry);
                out.wet = 1.0;
            } else if ground < front.climbs {
                // The water has been here, and has left again.
                let left_at = front.up + front.up * 1.45 * sqrt(max(1.0 - ground / front.climbs, 0.0));
                let dry = max(front.landed - left_at, 0.0);
                out.wet = max(out.wet, smoothstep(0.0, 0.06, front.climbs - ground) / (1.0 + dry * dry * 0.02));
            }
            // A line of bubbles stays where it turned back.
            if front.landed > front.up * 0.8 {
                let off = (ground - front.climbs * 0.97) / (0.006 + 0.014 * front.climbs);
                let line = exp(-off * off) * strong / (1.0 + max(front.landed - front.up, 0.0) * 0.35);
                out.line = max(out.line, 0.45 * line);
            }
        }
    }
    out.left = (1.0 - bare) * close;
    // The holes in the foam of a wave that breaks are full of bubbles too, and not dark.
    out.air = max(1.0 - clear, saturate(out.fresh * 2.0)) * close;
    out.fresh *= close;
    out.from_place = -ahead * carried;
    if coast.depth < 0.5 {
        out.film = here.height - ground;
        let covered_by = smoothstep(0.0, 0.012, out.film);
        out.fresh *= covered_by;
        out.left = max(out.left * covered_by, out.line);
    }
    return out;
}

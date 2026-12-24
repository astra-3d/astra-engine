// Draws the sea: a grid that the waves move, and the light of the sun and the sky on it.
// Needs `scene.wgsl`, the parts of the air, `common.wgsl` and `through.wgsl`.

struct VertexOut {
    @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) place: vec3f,
    // Where this water is at rest.
    @location(1) rest: vec2f,
    // How the water goes up, as far as the points of the grid can say.
    @location(2) slope: vec2f,
    // The part of the roughness along the wind and across it that is in `slope`, and the height
    // over the water at rest.
    @location(3) shown: vec3f,
    // How much waves push the water together, now and on average over the last seconds, in
    // spreads of a bell curve. Then the parts of these curves that are not shown.
    @location(4) push: vec4f,
    // The depth, height before surf, and the way to the shore.
    @location(5) shore: vec4f,
    // For lakes and rivers: the current, how white it is, and how much of a river is left.
    // For the sea: beach grade, horizontal discharge and sheet thickness.
    @location(6) flow: vec4f,
    // For lakes and rivers: the longest wave, divided by 2 pi.
    @location(7) @interpolate(flat) reach: f32,
    // The way to the shore in seconds, exactly.
    @location(8) time: f32,
    // The waves that run to the shore, one in each. See `traits_of`.
    @location(9) traits_0: vec4f,
    @location(10) traits_1: vec4f,
    @location(11) traits_2: vec4f,
    @location(12) traits_3: vec4f,
    // What these waves leave behind. See `remains_of`.
    @location(13) remains: vec3f,
    // What the sky sends down here. It is hardly different from point to point.
    @location(14) day: vec3f,
}

// The same without all that only the formula of the surf needs.
struct LessOut {
    @builtin(position) position: vec4f,
    @location(0) place: vec3f,
    @location(1) rest: vec2f,
    @location(2) slope: vec2f,
    @location(3) shown: vec3f,
    @location(4) push: vec4f,
    @location(5) shore: vec4f,
    @location(6) day: vec3f,
}

// Whether this is a lake or a river, and not the sea.
override IS_BODY = false;

// What of the shore a square can show. Code that never runs takes time too, as fewer pixels are
// worked on at once if each of them needs more room.
override HAS_FORMULA = true;
override HAS_WASH = true;
// Whether only the small square of flowing water is seen.
override IS_FINE = false;

// The seconds after which the pattern on flowing water begins again. Time has 1600 of them.
// The current is not the same everywhere, so with more of them the pattern would be stretched.
const FLOW_TIME = 2.048;

// Two patterns of flowing water. Each goes with the current for a while and then begins again,
// and is hidden when it does.
struct Flowing {
    // From where in the pattern a place gets its water.
    from_first: vec2f,
    from_last: vec2f,
    // The part of the first one.
    part: f32,
}

fn flowing(place: vec2f, flow: vec2f) -> Flowing {
    // Not everywhere at once, or one would see a beat. It has to change slowly from place to
    // place, or it would stretch the pattern too.
    let sector = place * (TURN / 1024.0);
    let bends = 0.35 * sin(dot(sector, vec2f(4.0, 2.0))) + 0.3 * sin(dot(sector, vec2f(-3.0, 6.0)) + 2.0);
    let turn = water.time / FLOW_TIME + bends;
    let first = fract(turn);
    let last = fract(turn + 0.5);
    // Another part of the pattern each time. After 800 times, these are whole pictures.
    let other = vec2f(12.16, 4.48);
    return Flowing(
        floor(turn) * other - flow * (first - 0.5) * FLOW_TIME,
        floor(turn + 0.5) * other + vec2f(61.0, 23.0) - flow * (last - 0.5) * FLOW_TIME,
        1.0 - abs(2.0 * first - 1.0),
    );
}

// The average of two patterns, that is as rough as each of them: slopes, and their squares.
fn both(first: vec4f, last: vec4f, part: f32) -> vec4f {
    let found = mix(last, first, part);
    return vec4f(found.xy / sqrt(part * part + (1.0 - part) * (1.0 - part)), found.zw);
}

// What ships have left behind at a place: how the water goes up along x and z, foam and
// bubbles.
fn wake_at(place: vec2f, ahead: vec2f, across: vec2f, foot: vec2f) -> vec4f {
    let near = (place - water.wake_near) / 256.0;
    let far = (place - water.wake_far) / 1024.0;
    let out = max(abs(near.x), abs(near.y));
    var found = vec4f(0.0);
    if out < 0.49 {
        found = textureSampleGrad(near_wakes, wave_sampler, near + 0.5, ahead * foot.x / 256.0, across * foot.y / 256.0);
    }
    let part = smoothstep(0.40, 0.48, out);
    let end = max(abs(far.x), abs(far.y));
    if part > 0.0 && end < 0.49 {
        let more = textureSampleGrad(far_wakes, wave_sampler, far + 0.5, ahead * foot.x / 1024.0, across * foot.y / 1024.0);
        found = mix(found, more * (1.0 - smoothstep(0.40, 0.48, end)), part);
    }
    return found;
}

// Bias for thin films. Where we have the actual sand triangles, leave only a
// small margin for the moving water grid crossing the edges of the triangles.
fn raised(position: vec4f, place: vec3f, depth: f32, fitted: f32) -> f32 {
    let up = (mix(0.07, 0.015, fitted) + 0.0005 * length(place)) * (1.0 - smoothstep(0.1, 0.6, depth));
    // On its way from the eye, light meets water that is higher so much earlier.
    let part = min(up / max(-place.y, 0.1), 0.5);
    return position.z / (1.0 - part);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) square_index: u32) -> VertexOut {
    return moved_point(index, square_index);
}

fn moved_point(index: u32, square_index: u32) -> VertexOut {
    let point = points[square_index * SIDE * SIDE + index];
    var out: VertexOut;
    out.place = point.place;
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.position.z = raised(out.position, out.place, unpack2x16float(point.shore).x, unpack4x8unorm(point.height).w);
    out.time = point.time;
    out.traits_0 = unpacked_traits(point.traits[0]);
    out.traits_1 = unpacked_traits(point.traits[1]);
    out.traits_2 = unpacked_traits(point.traits[2]);
    out.traits_3 = unpacked_traits(point.traits[3]);
    out.remains = vec3f(unpack2x16unorm(point.remains), point.carried);
    out.rest = at_rest(squares[square_index], index);
    out.slope = unpack2x16float(point.slope);
    // The last level has one pixel: the average of all ripples.
    let shown = unpack2x16float(point.shown) + textureLoad(ripple_slopes, vec2i(0), 8).zw
        + textureLoad(fine_slopes, vec2i(0), 8).zw;
    out.shown = vec3f(shown, unpack2x16float(point.height).x);
    out.push = vec4f(unpack2x16float(point.push), unpack2x16float(point.push_hidden));
    out.shore = vec4f(unpack2x16float(point.shore), unpack2x16snorm(point.towards));
    // Sea vertices use the river slots for grade and wash velocity.
    out.flow = vec4f(unpack4x8unorm(point.height).z * 0.25, unpack2x16float(point.discharge), point.thickness);
    out.reach = 1e6;
    out.day = daylight(point.place);
    return out;
}

// What the sky sends down, with the clouds that are overhead. Water mirrors them, so foam that
// knew only the light of a clear sky would be dark next to it.
fn daylight(place: vec3f) -> vec3f {
    return max(view.ambient, sky_light_from(place, vec3f(0.0, 1.0, 0.0), view.ambient, 1.0));
}

// For squares without the formula of the surf.
@vertex
fn less_vertex(@builtin(vertex_index) index: u32, @location(0) square_index: u32) -> LessOut {
    let all = moved_point(index, square_index);
    return LessOut(all.position, all.place, all.rest, all.slope, all.shown, all.push, all.shore, all.day);
}

@fragment
fn less_fragment(in: LessOut) -> @location(0) vec4f {
    var all: VertexOut;
    all.position = in.position;
    all.place = in.place;
    all.rest = in.rest;
    all.slope = in.slope;
    all.shown = in.shown;
    all.push = in.push;
    all.shore = in.shore;
    all.reach = 1e6;
    all.day = in.day;
    return seen_from_above(all);
}

// All ripples are shown where an eye looks down at the water at least this steeply: the sine of
// the angle. In a storm, it has to be steeper.
const FACED = 0.65;
// How many metres wide the average of ripples is where they are seen from the side.
const BLURRED = 0.1;

// How rough the wind makes the water at a place, around 1: gusts leave patches of ripples, and
// between them the water is smoother. `pixel` is how long a pixel is in metres: patches that are
// not much larger are left out.
fn gusts(place: vec2f, pixel: f32) -> f32 {
    let at = place * (TURN / 1024.0);
    let bend = vec2f(sin(dot(at, vec2f(5.0, -8.0)) + 1.3), sin(dot(at, vec2f(9.0, 4.0)) + 4.0));
    let wide = sin(dot(at, vec2f(11.0, 6.0)) + 1.9 * bend.x) * sin(dot(at, vec2f(-7.0, 13.0)) + 1.7 * bend.y);
    let small = sin(dot(at, vec2f(37.0, -22.0)) + 2.3 * bend.y + 1.5 * wide) * sin(dot(at, vec2f(26.0, 41.0)) + 2.1 * bend.x);
    return 1.0 + 0.38 * wide * (1.0 - smoothstep(20.0, 50.0, pixel)) + 0.24 * small * (1.0 - smoothstep(6.0, 14.0, pixel));
}

// How much of a picture that repeats every `size` metres is shown at this distance. Before one
// can see that it repeats, it all goes into the roughness.
fn repeats(size: f32, away: f32) -> f32 {
    return smoothstep(0.03, 0.08, size / away);
}

// A picture of slopes with 256 texels along a side. Where texels are larger than pixels, a smooth
// curve goes through 16 of them, as one would see the grid between only four.
fn slopes_at(picture: texture_2d<f32>, at: vec2f, along: vec2f, across: vec2f) -> vec4f {
    let texels = 256.0 * max(length(along), length(across));
    var found = vec4f(0.0);
    if texels > 0.5 {
        found = textureSampleGrad(picture, wave_sampler, at, along, across);
    }
    if texels < 1.0 {
        let place = at * 256.0 - 0.5;
        let corner = floor(place);
        let f = place - corner;
        let g = 1.0 - f;
        let w0 = g * g * g / 6.0;
        let w1 = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
        let w3 = f * f * f / 6.0;
        let low = w0 + w1;
        let high = 1.0 - low;
        // Between two texels, the sampler weighs them.
        let first = (corner - 0.5 + w1 / low) / 256.0;
        let last = (corner + 1.5 + w3 / high) / 256.0;
        let smooth_one = low.y * (low.x * textureSampleLevel(picture, wave_sampler, first, 0.0)
            + high.x * textureSampleLevel(picture, wave_sampler, vec2f(last.x, first.y), 0.0))
            + high.y * (low.x * textureSampleLevel(picture, wave_sampler, vec2f(first.x, last.y), 0.0)
            + high.x * textureSampleLevel(picture, wave_sampler, last, 0.0));
        found = mix(smooth_one, found, smoothstep(0.5, 1.0, texels));
    }
    return found;
}

// A picture of foam: the mean brightness in a pixel, how much of all differences in brightness are
// inside the pixel, from 0 to 1, and how foam gets higher along x and z.
fn foam_at(at: vec2f, along: vec2f, across: vec2f) -> vec4f {
    let found = textureSampleGrad(foam_threads, wave_sampler, at, along, across);
    // Brightnesses are spread evenly from 0 to 1, which has a variance of 1/12.
    return vec4f(found.x, saturate(12.0 * (found.y - found.x * found.x)), found.zw);
}

// How often its side can be halved. As in `foam.rs`.
const FOAM_LEVELS = 9.0;

// The same for a round pixel. `wide` is the logarithm of its width as a part of the picture.
fn foam_of(at: vec2f, wide: f32) -> vec4f {
    let found = textureSampleLevel(foam_threads, wave_sampler, at, wide + FOAM_LEVELS);
    return vec4f(found.x, saturate(12.0 * (found.y - found.x * found.x)), found.zw);
}

// The wash can come back to the same place on the ebb. While the water carries
// the threads, replace them a little at a time, as bubbles break and new ones form.
fn surf_threads(at: vec4f, along: vec4f, across: vec4f, blend: f32, detail: bool) -> vec4f {
    var first = foam_at(at.xy / 12.8, along.xy / 12.8, across.xy / 12.8);
    var last = foam_at(at.zw / 12.8, along.zw / 12.8, across.zw / 12.8);
    if detail {
        first = with_bubbles(first, at.xy, along.xy, across.xy);
        last = with_bubbles(last, at.zw, along.zw, across.zw);
    }
    let part = smoothstep(0.0, 1.0, blend);
    let mixed = mix(last, first, part);
    // Keep the spread about the mean, or the holes would close at every turn.
    let scale = inverseSqrt(part * part + (1.0 - part) * (1.0 - part));
    return vec4f(saturate(0.5 + (mixed.x - 0.5) * scale), mixed.y, mixed.zw * scale);
}

// The small bubbles of foam, on top of its `threads`. As a picture that is magnified is only
// blurred, there are two finer ones. What a pixel cannot show of them counts as hidden, so foam
// covers as much and is as calm from everywhere.
fn with_bubbles(threads: vec4f, at: vec2f, along: vec2f, across: vec2f) -> vec4f {
    // From the side a pixel is long and narrow. For things this small one reading is enough, a
    // little wider than the mean of both.
    let wide = 0.25 * log2(max(dot(along, along) * dot(across, across), 1e-24)) + 1.0;
    let small = foam_of(at.yx / 2.56, wide - log2(2.56));
    let least = foam_of((at + vec2f(0.31, 0.17)) / 0.512, wide - log2(0.512));
    let parts = vec3f(1.0, 0.45, 0.36);
    let all = inverseSqrt(dot(parts, parts));
    let squares = parts * parts * all * all;
    return vec4f(
        saturate(0.5 + dot(vec3f(threads.x, small.x, least.x) - 0.5, parts) * all),
        dot(vec3f(threads.y, small.y, least.y), squares),
        threads.zw + 0.8 * small.wz + 1.1 * least.zw,
    );
}

// How much of a pixel is white if `part` of the water around it is: the part of its
// brightnesses that is below. For a pixel with all of them, that is `part` itself.
fn covered(part: f32, threads: vec2f) -> f32 {
    let soft = 0.3 * (1.0 - threads.y);
    let wide = sqrt(threads.y + soft * soft);
    // None are below 0 or above 1, so without foam there is none, however wide a pixel is.
    let lowest = max(threads.x - 0.5 * wide, -0.5 * soft);
    let highest = min(threads.x + 0.5 * wide, 1.0 + 0.5 * soft);
    return saturate((part * (1.0 + soft) - 0.5 * soft - lowest) / (highest - lowest));
}

// The image of a light: how many facets have the slope that sends it to the eye.
fn glitter_of(toward: vec3f, size: f32, to_eye: vec3f, normal: vec3f, slope: vec2f, rough_sea: vec3f, ahead: vec2f) -> f32 {
    let half_way = normalize(toward + to_eye);
    if toward.y <= -0.02 || half_way.y <= 0.01 { return 0.0; }
    // A lamp with a size shines in more facets: half its angle, as a slope.
    let rough = rough_sea + vec3f(vec2f(0.25 * size * size), 0.0);
    let rough_along = dot(ahead * ahead, rough.xy) + 2.0 * ahead.x * ahead.y * rough.z;
    let wanted = -half_way.xz / half_way.y - slope;
    let area = rough.x * rough.y - rough.z * rough.z;
    let unlikely = (rough.y * wanted.x * wanted.x - 2.0 * rough.z * wanted.x * wanted.y
        + rough.x * wanted.y * wanted.y) / area;
    let many = exp(-0.5 * unlikely) / (TURN * sqrt(area));
    let eye_up = max(dot(normal, to_eye), 0.02);
    let to_light = normalize(toward.xz + vec2f(1e-6, 0.0));
    let rough_light = dot(to_light * to_light, rough.xy) + 2.0 * to_light.x * to_light.y * rough.z;
    let free = 1.0 + hidden(eye_up, rough_along) + hidden(max(dot(normal, toward), 0.02), rough_light);
    let square = half_way.y * half_way.y;
    // Steep water has more surface than the place that it covers.
    return min(PI * mirrored(dot(half_way, to_eye)) * many * normal.y / (4.0 * square * square * eye_up * free), 200.0);
}

// Light goes from heap to heap in foam, so the shade in it is less blue and its sunny side less
// yellow than on a wall.
fn whiter(light: vec3f) -> vec3f {
    return mix(light, vec3f(dot(light, vec3f(0.2126, 0.7152, 0.0722))), 0.6);
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    return seen_from_above(in);
}

fn seen_from_above(in: VertexOut) -> vec4f {
    let away = length(in.place);
    let to_eye = -in.place / away;
    let sun = view.sun_direction;
    let ahead = normalize(in.place.xz + vec2f(1e-6, 0.0));
    let across = across_of(ahead);
    let facing = dot(normalize(vec3f(-in.slope.x, 1.0, -in.slope.y)), to_eye);
    var foot = footprint(away, facing);

    // What a pixel cannot show of the waves goes into the roughness, up to that of a real sea.
    let side = across_of(water.wind);
    let far = select(1.0 - near_part(away), 1.0, IS_BODY);
    var slope = in.slope;
    var turned = water.rough - in.shown.xy - water.short_rough;
    if far > 0.0 {
        let at = (in.rest + water.corner) / 1024.0 + 0.5;
        let short = textureSampleGrad(short_slopes, wave_sampler, at, ahead * foot.x / 1024.0, across * foot.y / 1024.0);
        let clear = repeats(1024.0, away);
        // They are around 12 m long.
        let left = far * held(0.52, max(in.shore.x, 0.0), in.reach);
        slope += (water.wind * short.x + side * short.y) * left * clear;
        turned += max(short.zw - short.xy * short.xy * clear * clear, vec2f(0.0)) * left * left;
    }
    let on_water = in.rest + water.corner;
    var flow = Flowing(vec2f(0.0), vec2f(0.0), 1.0);
    // Most of a lake stands still.
    let flows = IS_BODY && any(in.flow.xy != vec2f(0.0));
    if flows {
        flow = flowing(on_water, in.flow.xy);
    }
    let patches = foam_at(on_water / 128.0, ahead * foot.x / 128.0, across * foot.y / 128.0);
    var surf = NO_SURF;
    // The part of the water that is simulated here.
    var live = 0.0;
    if HAS_WASH && dot(in.shore.zw, in.shore.zw) > 1e-4 && in.shore.x < 8.0 {
        live = 1.0;
        if HAS_FORMULA {
            live = wash_part(in.rest);
        }
    }
    var flown: Flown;
    var rim = 1.0;
    var faces = facing;
    if HAS_FORMULA || HAS_WASH {
        let grid = max(min(away / 54.0, away * sqrt(away) / water.root), 0.5);
        if HAS_FORMULA && live < 1.0 {
            surf = surf_at(Coast(in.shore.x, in.time, in.shore.zw, in.flow.x), in.traits_0, in.traits_1, in.traits_2, in.traits_3, in.remains, foot.y * 2.0, grid, patches.x, in.shore.y);
        }
        if live > 0.0 {
            var fine = 1.0;
            if !IS_FINE {
                fine = wash_fine(in.rest);
            }
            flown = wash_look(on_water, fine);
            surf = mix_surf(surf, flown.surf, live);
        }
        slope += surf.slope;
        // Close by, one sees that the grid goes on there.
        rim = mix(1.0, rim_of(dot(normalize(vec3f(-slope.x, 1.0, -slope.y)), to_eye)), smoothstep(0.02, 0.05, away * water.pixel));
        if any(surf.slope != vec2f(0.0)) {
            // The front of a wave faces the eye more than the water around it.
            faces = dot(normalize(vec3f(-slope.x, 1.0, -slope.y)), to_eye);
            foot = footprint(away, faces);
        }
        flow.from_first = surf.from_place;
    }
    // Waves that lean squeeze the pattern of the foam, so there its footprint is measured.
    var foam_place = on_water + flow.from_first;
    if surf.is_near {
        // Small eddies, periodic across sectors and when the clock wraps.
        let at = foam_place * (TURN / 1024.0);
        let turns = water.time * (TURN / 3276.8);
        let shear = 0.04 + 0.035 * saturate(length(flow.from_first) * 0.35);
        foam_place += shear * sin(vec2f(dot(at, vec2f(351.0, -697.0)), dot(at, vec2f(587.0, 283.0)))
            + vec2f(1031.0, -857.0) * turns);
    }
    var wash = Flowing(vec2f(0.0), vec2f(0.0), 1.0);
    var velocity = vec2f(0.0);
    if HAS_FORMULA && surf.is_near && live < 1.0 {
        // Interpolate discharge before dividing. Dry vertices then have
        // no weight, so they cannot stretch the moving threads at the edge.
        velocity = in.flow.yz / max(in.flow.w, 0.004) * (1.0 - smoothstep(0.0, 0.5, in.shore.x));
        wash = flowing(foam_place, velocity);
    }
    // Each pattern compresses differently where the flow turns. Filter
    // both at their own footprint, including the gradient of velocity.
    var strands = foam_place.xyxy + vec4f(wash.from_first, wash.from_last);
    if live > 0.5 {
        strands = flown.strands;
        wash.part = flown.part;
        velocity = flown.velocity;
    }
    let strands_x = dpdx(strands);
    let strands_y = dpdy(strands);
    let foam_x = dpdx(foam_place);
    let foam_y = dpdy(foam_place);
    // How deep the water is for what is different on the beach. The simulation knows it, and the
    // formula only knows where the beach is.
    let shoal = mix(in.shore.x, max(surf.film, 0.0), live);
    let is_beach = (HAS_FORMULA || HAS_WASH) && shoal < 0.5;
    // On water that is as thin as a hand, wind makes no waves.
    let calmed = mix(1.0, saturate(0.06 + 3.0 * surf.film), surf.sheet * live);
    turned *= calmed * calmed;
    if is_beach && surf.is_near {
        // The last centimetres break up into tongues. Water and foam use the
        // same moving edge, including the shallow gaps between the tongues.
        // Without water there is nothing that moves.
        var froth = vec4f(0.0);
        if surf.film > 0.0 {
            let a = foam_at(strands.xy / 5.12, strands_x.xy / 5.12, strands_y.xy / 5.12);
            let b = foam_at(strands.zw / 5.12, strands_x.zw / 5.12, strands_y.zw / 5.12);
            froth = mix(b, a, smoothstep(0.0, 1.0, wash.part));
        }
        let beach = 1.0 - smoothstep(0.0, 0.5, shoal);
        // Sand holds a fixed pattern as the sheet thins. A moving hole
        // cannot turn exposed sand back into a fresh patch of water.
        let grains = foam_at(on_water / 2.56, ahead * foot.x / 2.56, across * foot.y / 2.56);
        let holes = mix(grains.x, froth.x, 0.78 * smoothstep(0.0, 0.024, surf.film));
        let edge = 1.0 - smoothstep(0.0, 0.065, abs(surf.film));
        surf.film += (0.5 - holes) * min(0.048, 1.3 * abs(surf.film)) * edge;
        surf.left *= 1.0 + beach * (0.42 - 0.98 * holes);
        surf.fresh *= 1.0 - 0.34 * beach * holes;
        // Spray and entrained air share one switch. Broad white patches stay
        // on the moving surface, constrained by the same film as the tongues.
        let contact = saturate(surf.impact * water.spray * (1.0 - smoothstep(16.0, 30.0, away)));
        surf.fresh += (1.0 - surf.fresh) * contact * (0.98 - 0.58 * holes);
        surf.air = max(surf.air, contact);
        surf.line *= 1.0 - smoothstep(0.06, 0.35, grains.x);
        surf.wet *= 1.0 - 0.3 * grains.x * (1.0 - surf.wet);
        // Small ridges travel down the slope with the returning film.
        // Fade them out before the sand takes over the reflection.
        let ebb = smoothstep(0.03, 0.85, -dot(velocity, normalize(in.shore.zw)));
        slope += 0.18 * froth.zw * ebb * smoothstep(0.004, 0.026, surf.film);
        // As the film drains, the sand grains scatter the reflection.
        turned += vec2f(0.035 * beach * (1.0 - surf.wet) * edge);
    }
    let blur = min(0.025, 0.5 * fwidth(surf.film));
    let water_here = smoothstep(-blur, 0.022 + blur, surf.film);
    // The chance of foam changes inside of a pixel too, which is like more differences there.
    let foam_edges = fwidth(vec2f(surf.fresh, surf.left) * water_here);
    let foam_spread = max(foam_edges.x, foam_edges.y);
    // A front gets steep within a pixel or two. Without the slopes between them, the sun would
    // draw a dotted line along it.
    let bend_x = dpdx(surf.slope);
    let bend_y = dpdy(surf.slope);
    let bend = vec2f(length(vec2f(dot(bend_x, water.wind), dot(bend_y, water.wind))), length(vec2f(dot(bend_x, side), dot(bend_y, side))));
    turned += min(0.25 * bend * bend, vec2f(0.3)) + 0.01 * smoothstep(0.1, 0.7, length(surf.slope));
    // On steep water, the same ripples are larger differences in slope. Without this, the sun has an
    // image there that is many times too bright.
    turned *= pow(1.0 + dot(surf.slope, surf.slope), 1.5);
    // An eye close to the water does not see the backs of ripples, and those that it sees hide
    // others. A picture of slopes knows nothing of that, so there the short ones are
    // roughness, however many pixels there are.
    let faced = smoothstep(0.0, max(FACED, 2.5 * sqrt(water.rough.x + water.rough.y)), faces);
    let wide = max(foot, vec2f(BLURRED * (1.0 - faced)));
    // Sand that is only wet has none that one could see.
    let has_ripples = !(is_beach && surf.film <= 0.0 && surf.sheet >= 1.0);
    var ripples = vec4f(0.0);
    if has_ripples {
        ripples = slopes_at(ripple_slopes, (on_water + flow.from_first) / 32.0, ahead * wide.x / 32.0, across * wide.y / 32.0);
    }
    if flows {
        let last = slopes_at(ripple_slopes, (on_water + flow.from_last) / 32.0, ahead * wide.x / 32.0, across * wide.y / 32.0);
        ripples = both(ripples, last, flow.part);
    }
    let clear = repeats(32.0, away);
    // Ripples die where there is hardly any water.
    var rippled = mix(0.25, 1.0, saturate(shoal * 1.5));
    rippled *= gusts(on_water, foot.x);
    rippled *= mix(1.0, saturate(0.05 + surf.film * 5.0), surf.sheet);
    if IS_BODY {
        // Currents stir up the water.
        rippled *= 1.0 + min(0.08 * length(in.flow.xy), 0.4);
    }
    slope += (water.wind * ripples.x + side * ripples.y) * clear * rippled;
    turned += max(ripples.zw - ripples.xy * ripples.xy * clear * clear, vec2f(0.0)) * rippled * rippled;
    let fine_clear = repeats(4.0, away);
    var fine = vec4f(0.0, 0.0, textureLoad(fine_slopes, vec2i(0), 8).zw);
    if fine_clear > 0.0 && has_ripples {
        fine = slopes_at(fine_slopes, (on_water + flow.from_first) / 4.0, ahead * wide.x / 4.0, across * wide.y / 4.0);
        if flows {
            let last = slopes_at(fine_slopes, (on_water + flow.from_last) / 4.0, ahead * wide.x / 4.0, across * wide.y / 4.0);
            fine = both(fine, last, flow.part);
        }
    }
    slope += (water.wind * fine.x + side * fine.y) * fine_clear * rippled;
    turned += max(fine.zw - fine.xy * fine.xy * fine_clear * fine_clear, vec2f(0.0)) * rippled * rippled;
    turned = max(turned, vec2f(LEAST_ROUGH));
    if IS_BODY {
        // Rapids.
        surf.fresh = in.flow.z * 0.8;
        surf.left = in.flow.z;
    }
    var stirred = 0.0;
    var air = 0.0;
    if water.wakes > 0u {
        let wake = wake_at(in.place.xz, ahead, across, foot);
        slope += wake.xy;
        stirred = saturate(wake.z);
        air = saturate(wake.w);
    }
    air = max(air, surf.air);
    let rough = turned.x * vec3f(water.wind * water.wind, water.wind.x * water.wind.y)
        + turned.y * vec3f(side * side, side.x * side.y);
    let rough_along = dot(ahead * ahead, rough.xy) + 2.0 * ahead.x * ahead.y * rough.z;

    // Between points of the grid, a crest can seem to face away from the eye that sees it.
    // Nothing would shine there, so it is turned until it faces the eye.
    let level = max(length(to_eye.xz), 1e-4);
    slope += ahead * max((LEAST_FACING - to_eye.y) / level - dot(slope, ahead), 0.0);

    // How much light facets send back, for three slopes that stand for all of them. The sky is
    // smooth, and its clouds are blurred by how rough the water is, so the average way is enough
    // for its light.
    var ways = vec3f(0.0);
    var seen = 0.0;
    var sent_back = 0.0;
    let step_ahead = ahead * sqrt(3.0 * rough_along);
    for (var i = -1; i <= 1; i++) {
        let tilted = slope + step_ahead * f32(i);
        let long_normal = vec3f(-tilted.x, 1.0, -tilted.y);
        // A facet that is turned away more covers less of the picture.
        let area = max(dot(long_normal, to_eye), 0.0) * select(1.0, 4.0, i == 0);
        let normal = normalize(long_normal);
        let cosine = dot(normal, to_eye);
        var way = 2.0 * cosine * normal - to_eye;
        // Light that comes from below was mirrored by other water before.
        way = normalize(vec3f(way.x, abs(way.y) + 1e-3, way.z));
        let part = mirrored(cosine) * area;
        ways += part * way;
        sent_back += part;
        seen += area;
    }
    sent_back /= max(seen, 1e-4);
    let day = in.day;
    let mirror = sent_back * sky_light_from(in.place, normalize(ways), view.ambient, 2.0 * sqrt(turned.x + turned.y));

    let normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, sun, in.place);
    let sunlight = view.sun_color * reached;

    // Clouds spread most of the light that they let through, so in their shade the sun has no
    // sharp image on the waves long before it is dark there.
    let glitter = glitter_of(sun, 0.0, to_eye, normal, slope, rough, ahead) * smoothstep(0.35, 0.9, reached)
        // The steep front of a wave is torn by water that falls, and is no mirror.
        * (1.0 - 0.85 * smoothstep(0.3, 0.9, length(surf.slope)));

    // What comes out of the water: its own light, and what lies in it.
    let into = 1.0 - sent_back;
    // The sun goes into the side of a wave that faces it, and comes out where the eye looks into
    // the water more steeply. High water has more light in it than the troughs.
    let entered = max(dot(normal, sun), 0.0);
    let into_wave = max(dot(normal, to_eye), 0.0);
    let raised = clamp(in.shown.z * water.high, -1.0, 1.0);
    let lively = 0.55 + 0.9 * into_wave * into_wave + 0.3 * raised;
    var body = water.deep * lively * (1.6 * sunlight * entered + view.ambient);
    var behind = Behind(vec3f(0.0), vec3f(0.0), 1e6);
    if water.see > 0.0 {
        behind = behind_water(in.position.xy, in.place, 1.0 / in.position.w, slope, reached);
        body = mix(body, behind.light, behind.through);
    }
    // Crests that the sun is behind.
    let through = pow(max(dot(sun, -to_eye), 0.0), 4.0) * pow(max(0.5 - 0.5 * dot(sun, normal), 0.0), 3.0);
    let crest = saturate(in.shown.z * water.high) * through * 6.0;
    body += water.crest * sunlight * crest;
    // The front of a wave that breaks mirrors little of the sky, but the wave is thin, and the
    // light of the day comes through from behind.
    let thin_front = saturate(dot(surf.slope, ahead)) * saturate(0.3 + in.shown.z * water.high);
    body += water.crest * (0.5 * sunlight * max(sun.y, 0.0) + day) * thin_front;

    // Thin water on the beach has few bubbles over each other, and shows the sand.
    let thick = select(1.0, mix(1.0 - exp(-5.0 * max(surf.film, 0.0)), 1.0, smoothstep(0.2, 0.5, shoal)), is_beach);
    air *= thick;
    // Bubbles send light back before the water takes much of it.
    body = mix(body, water.crest * 1.6 * (sunlight * max(sun.y, 0.0) + day), air * 0.6);

    var light = mirror + glitter * sunlight + into * body;

    // Lamps: their image on the waves, and what they light in the water and in foam.
    var lamps = vec3f(0.0);
    var walk = lights_at(in.place);
    for (var i = next_light(&walk); i != NO_LIGHT; i = next_light(&walk)) {
        let lamp = light_here(i, in.place);
        let up = max(dot(normal, lamp.toward), 0.0);
        light += lamp.color * (glitter_of(lamp.toward, lamp.size, to_eye, normal, slope, rough, ahead) + into * water.deep * up);
        lamps += lamp.color * up;
    }

    // The bed knows better than the picture behind how thick water on the beach is. Sand is still
    // wet where it was.
    if is_beach {
        var ground = behind.light;
        if behind.depth > 0.4 && water.see > 0.0 {
            // The bed knows the ground to a few centimetres only. Over the edge of a beach that is
            // seen from the side, sand that is too high stands before the sea, and what lies behind
            // it is the dark ground of that. The sand is a little lower in the picture.
            let lower = clamp(0.25 / (away * water.pixel), 1.0, 12.0);
            let at = min(in.position.xy + vec2f(0.0, lower), vec2f(water.pixels_x, water.pixels_y) - 1.0);
            ground = textureLoad(behind_color, vec2i(at), 0).rgb;
        }
        let sand = ground * (1.0 - 0.27 * surf.wet) + mirror * (0.54 * surf.wet * surf.wet);
        light = mix(sand, light, water_here);
    }

    // Foam. Waves that are too small to be shown leave a chance that there is some.
    let ragged = (patches.x - 0.5) * sqrt(12.0 * RAGGED);
    let hidden_push = sqrt(max(in.push.zw, vec2f(0.0)) + RAGGED * patches.y + SOFT);
    let over = (in.push.xy + ragged - water.foam_limit) / hidden_push;
    // Most of the sea has none, and is done here. The chance starts from 0 there.
    var chance = max(1.0 / (1.0 + exp(-1.7 * over)) - LEAST_FOAM, vec2f(0.0));
    // Water that has just been stirred up is white, and later has holes.
    chance.x = max(chance.x, stirred * 1.6 - 0.8);
    chance.y = max(chance.y, stirred);
    chance.x = max(chance.x, surf.fresh);
    chance.y = max(chance.y, surf.left);
    if is_beach {
        chance *= water_here;
    }
    // Things that stick out of the water. On the shore, foam comes and goes with the waves.
    if behind.depth < 0.5 && in.shore.x > 1.0 {
        chance.y = max(chance.y, 0.5 * (1.0 - smoothstep(0.05, 0.5, behind.depth)));
    }
    if max(chance.x, chance.y) > 0.0 {
        let foam_along = select(ahead * foot.x, foam_x, surf.is_near);
        let foam_across = select(across * foot.y, foam_y, surf.is_near);
        var threads: vec4f;
        if surf.is_near {
            threads = surf_threads(strands, strands_x, strands_y, wash.part, is_beach && away < 40.0);
        } else {
            threads = foam_at(foam_place / 8.0, foam_along / 8.0, foam_across / 8.0);
        }
        threads.y = saturate(threads.y + foam_spread * foam_spread);
        if flows {
            let last = foam_at((on_water + flow.from_last) / 8.0, ahead * foot.x / 8.0, across * foot.y / 8.0);
            threads = mix(last, threads, flow.part);
        }
        if away < 40.0 && !(surf.is_near && is_beach) {
            threads = with_bubbles(threads, foam_place, foam_along, foam_across);
        }
        // White water falling down a steep front churns faster than the pattern follows.
        let churn = 0.55 * smoothstep(0.08, 0.55, length(surf.slope));
        threads = mix(threads, vec4f(0.5, 1.0, 0.0, 0.0), churn);
        // What is fresh is thick, and what is left behind has holes.
        let fresh = covered(chance.x, threads.xy);
        let thin = min(chance.y * mix(0.9, 0.66, live), 0.5);
        let left = covered(thin, threads.xy);
        // The last of it is thin and lets the water through.
        let faint = mix(0.8, 0.35 + 0.55 * smoothstep(0.0, 0.35, chance.y), live);
        let white = saturate(max(fresh * 0.97, left * faint));
        // Around foam and under it, the water is full of bubbles, which send light back.
        let bubbles = saturate(max(chance.x * 1.2, chance.y * 0.6)) * (1.0 - white);
        let cloudy = water.crest * 1.8 * (sunlight * max(sun.y, 0.0) + lamps + day);
        light = mix(light, mirror + glitter * sunlight + into * cloudy, bubbles * 0.75 * thick);
        // Thick foam stands up in heaps, which have a side in the light and one in the shade.
        // Light goes on inside of foam, so the steep front of a wave is not dark.
        let round = normalize(vec3f(-slope.x * 0.35, 1.0, -slope.y * 0.35));
        // Light inside of foam fills the shade that a low sun would leave.
        let relief = mix(1.2, 1.8, saturate(chance.x)) * mix(0.15, 1.0, saturate(sun.y * 2.0));
        let heaps = normalize(round - vec3f(threads.z, 0.0, threads.w) * relief);
        // Thin foam lets the water through, and bubbles have shade between them.
        let shade = mix(threads.x, 0.5 * max(chance.x, thin), threads.y);
        // Light also goes around in foam, so what faces away from the sun is not dark. It is no
        // more light than comes down, or foam would be orange in the evening.
        let lit = saturate(dot(heaps, sun) * 0.5 + 0.5 * sun.y) * step(0.0, sun.y);
        // Fresh foam is as white as snow, and what is left is thin.
        let bright = mix(mix(1.0, 0.8, saturate(sun.y * 2.0)), 1.0, live * (0.45 + 0.55 * saturate(chance.x)));
        let foam = water.foam * bright * (1.0 - 0.35 * shade) * (whiter(sunlight * lit + day) + lamps);
        light = mix(light, foam, white * select(1.0, rim, surf.is_near));
    }
    // Stranded bubbles fade in place, independent of the next wave's current.
    if is_beach && surf.line > 0.0 {
        let left = water.foam * (whiter(sunlight * max(sun.y, 0.0) + day) + lamps);
        light = mix(light, left, surf.line * (1.0 - water_here));
    }
    // Water that ends does so softly.
    if !is_beach && behind.depth < SOFT_EDGE {
        light = mix(behind.light, light, smoothstep(0.0, SOFT_EDGE, behind.depth));
    }
    return vec4f(light, select(1.0, in.flow.w, IS_BODY));
}

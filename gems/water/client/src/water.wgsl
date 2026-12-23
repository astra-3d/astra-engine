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
    // The depth, how many seconds waves need to the shore, and the way there.
    @location(5) shore: vec4f,
    // For lakes and rivers: the current, how white it is, and how much of a river is left.
    @location(6) flow: vec4f,
    // For lakes and rivers: the longest wave, divided by 2 pi.
    @location(7) @interpolate(flat) reach: f32,
}

// Whether this is a lake or a river, and not the sea.
override IS_BODY = false;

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

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) square_index: u32) -> VertexOut {
    let point = points[square_index * SIDE * SIDE + index];
    var out: VertexOut;
    out.place = point.place;
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.rest = at_rest(squares[square_index], index);
    out.slope = unpack2x16float(point.slope);
    // The last level has one pixel: the average of all ripples.
    let shown = unpack2x16float(point.shown) + textureLoad(ripple_slopes, vec2i(0), 8).zw
        + textureLoad(fine_slopes, vec2i(0), 8).zw;
    out.shown = vec3f(shown, unpack2x16float(point.height).x);
    out.push = vec4f(unpack2x16float(point.push), unpack2x16float(point.push_hidden));
    out.shore = vec4f(unpack2x16float(point.shore), unpack2x16snorm(point.towards));
    out.flow = vec4f(0.0, 0.0, 0.0, 1.0);
    out.reach = 1e6;
    return out;
}

// All ripples are shown where an eye looks down at the water at least this steeply: the sine of
// the angle. In a storm, it has to be steeper.
const FACED = 0.65;
// How many metres wide the average of ripples is where they are seen from the side.
const BLURRED = 0.1;

struct Surf {
    slope: vec2f,
    // The chance of foam that is new, and that is left.
    fresh: f32,
    left: f32,
}

// Waves that break on their way to the shore. `place` is in a sector, and `wide` how long a pixel
// is in metres.
fn surf_at(shore: vec4f, place: vec2f, wide: f32) -> Surf {
    let near = length(shore.zw);
    let depth = shore.x;
    // They break where the water is not much deeper than they are high.
    let breaks = (1.0 - smoothstep(0.9, 2.0, depth / water.surf)) * smoothstep(-0.3, 0.02, depth) * smoothstep(0.2, 0.6, near);
    if breaks <= 0.0 {
        return Surf(vec2f(0.0), 0.0, 0.0);
    }
    // They do not arrive everywhere at once. Whole numbers of waves fit into a sector.
    let sector = place * (TURN / 1024.0);
    let bends = sin(dot(sector, vec2f(7.0, 4.0))) + 0.7 * sin(dot(sector, vec2f(-9.0, 16.0)) + 1.7)
        + 0.4 * sin(dot(sector, vec2f(31.0, 22.0)) + 4.1) + 0.25 * sin(dot(sector, vec2f(-43.0, 57.0)));
    let turn = (shore.y + water.time) / BEAT + bends * 0.16;
    // Seconds since the front has passed.
    let since = fract(turn) * BEAT;
    // Some waves are higher than others.
    let each = floor(turn);
    let high = 0.55 + 0.45 * fract(sin((each - 400.0 * floor(each / 400.0)) * 12.9898) * 437.585);
    let speed = sqrt(9.81 * max(depth, 0.15));
    let soft = max(0.12, wide / speed);
    let front = smoothstep(0.0, soft, since) * (1.0 - smoothstep(BEAT - soft, BEAT, since));
    let strong = breaks * high;
    // The front falls towards the shore, and the water behind it slowly gets level.
    let steep = 0.55 * exp(-since * since * 6.0) * front - 0.05 * exp(-since * 0.8);
    return Surf(
        -shore.zw / near * steep * strong * min(water.surf, 1.0),
        strong * front * exp(-since * 0.9) * 1.1,
        strong * front * exp(-since * 0.35) * 0.75,
    );
}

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
    return min(PI * mirrored(dot(half_way, to_eye)) * many / (4.0 * square * square * eye_up * free), 200.0);
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let away = length(in.place);
    let to_eye = -in.place / away;
    let sun = view.sun_direction;
    let ahead = normalize(in.place.xz + vec2f(1e-6, 0.0));
    let across = across_of(ahead);
    let facing = dot(normalize(vec3f(-in.slope.x, 1.0, -in.slope.y)), to_eye);
    let foot = footprint(away, facing);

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
    // An eye close to the water does not see the backs of ripples, and those that it sees hide
    // others. A picture of slopes knows nothing of that, so there the short ones are
    // roughness, however many pixels there are.
    let faced = smoothstep(0.0, max(FACED, 2.5 * sqrt(water.rough.x + water.rough.y)), facing);
    let wide = max(foot, vec2f(BLURRED * (1.0 - faced)));
    var ripples = slopes_at(ripple_slopes, (on_water + flow.from_first) / 32.0, ahead * wide.x / 32.0, across * wide.y / 32.0);
    if flows {
        let last = slopes_at(ripple_slopes, (on_water + flow.from_last) / 32.0, ahead * wide.x / 32.0, across * wide.y / 32.0);
        ripples = both(ripples, last, flow.part);
    }
    let clear = repeats(32.0, away);
    // Ripples die where there is hardly any water.
    var rippled = mix(0.25, 1.0, saturate(in.shore.x * 1.5));
    rippled *= gusts(on_water, foot.x);
    if IS_BODY {
        // Currents stir up the water.
        rippled *= 1.0 + min(0.08 * length(in.flow.xy), 0.4);
    }
    slope += (water.wind * ripples.x + side * ripples.y) * clear * rippled;
    turned += max(ripples.zw - ripples.xy * ripples.xy * clear * clear, vec2f(0.0)) * rippled * rippled;
    let fine_clear = repeats(4.0, away);
    var fine = vec4f(0.0, 0.0, textureLoad(fine_slopes, vec2i(0), 8).zw);
    if fine_clear > 0.0 {
        fine = slopes_at(fine_slopes, (on_water + flow.from_first) / 4.0, ahead * wide.x / 4.0, across * wide.y / 4.0);
        if flows {
            let last = slopes_at(fine_slopes, (on_water + flow.from_last) / 4.0, ahead * wide.x / 4.0, across * wide.y / 4.0);
            fine = both(fine, last, flow.part);
        }
    }
    slope += (water.wind * fine.x + side * fine.y) * fine_clear * rippled;
    turned += max(fine.zw - fine.xy * fine.xy * fine_clear * fine_clear, vec2f(0.0)) * rippled * rippled;
    turned = max(turned, vec2f(LEAST_ROUGH));
    // Waves shorter than the points can show also feel the ground.
    let patches = foam_at(on_water / 128.0, ahead * foot.x / 128.0, across * foot.y / 128.0);
    var surf = Surf(vec2f(0.0), 0.0, 0.0);
    if IS_BODY {
        // Rapids.
        surf.fresh = in.flow.z * 0.8;
        surf.left = in.flow.z;
    } else {
        surf = surf_at(in.shore, on_water, foot.x);
        slope += surf.slope;
    }
    var stirred = 0.0;
    var air = 0.0;
    if water.wakes > 0u {
        let wake = wake_at(in.place.xz, ahead, across, foot);
        slope += wake.xy;
        stirred = saturate(wake.z);
        air = saturate(wake.w);
    }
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
    let mirror = sent_back * sky_light_from(in.place, normalize(ways), view.ambient, 2.0 * sqrt(turned.x + turned.y));

    let normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, sun, in.place);
    let sunlight = view.sun_color * reached;

    // Clouds spread most of the light that they let through, so in their shade the sun has no
    // sharp image on the waves long before it is dark there.
    let glitter = glitter_of(sun, 0.0, to_eye, normal, slope, rough, ahead) * smoothstep(0.35, 0.9, reached);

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
    let through = pow(max(dot(sun, -to_eye), 0.0), 4.0) * pow(0.5 - 0.5 * dot(sun, normal), 3.0);
    let crest = saturate(in.shown.z * water.high) * through * 6.0;
    body += water.crest * sunlight * crest;

    // Bubbles send light back before the water takes much of it.
    body = mix(body, water.crest * 1.6 * (sunlight * max(sun.y, 0.0) + view.ambient), air * 0.6);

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
    // Things that stick out of the water. On the shore, foam comes and goes with the waves.
    if behind.depth < 0.5 && in.shore.x > 1.0 {
        chance.y = max(chance.y, 0.5 * (1.0 - smoothstep(0.05, 0.5, behind.depth)));
    }
    if max(chance.x, chance.y) > 0.0 {
        var threads = foam_at((on_water + flow.from_first) / 8.0, ahead * foot.x / 8.0, across * foot.y / 8.0);
        if flows {
            let last = foam_at((on_water + flow.from_last) / 8.0, ahead * foot.x / 8.0, across * foot.y / 8.0);
            threads = mix(last, threads, flow.part);
        }
        // What is fresh is thick, and what is left behind has holes.
        let fresh = covered(chance.x, threads.xy);
        let thin = min(chance.y * 0.9, 0.5);
        let left = covered(thin, threads.xy);
        let white = saturate(max(fresh * 0.97, left * 0.7));
        // Around foam and under it, the water is full of bubbles, which send light back.
        let bubbles = saturate(max(chance.x * 1.2, chance.y * 0.6)) * (1.0 - white);
        let cloudy = water.crest * 1.8 * (sunlight * max(sun.y, 0.0) + lamps + view.ambient);
        light = mix(light, mirror + glitter * sunlight + into * cloudy, bubbles * 0.75);
        // Thick foam stands up in heaps, which have a side in the light and one in the shade.
        let heaps = normalize(normal - vec3f(threads.z, 0.0, threads.w) * mix(1.2, 2.5, saturate(chance.x)));
        // Thin foam lets the water through, and bubbles have shade between them.
        let shade = mix(threads.x, 0.5 * max(chance.x, thin), threads.y);
        // Light also goes around in foam, so what faces away from the sun is not dark.
        let lit = saturate(dot(heaps, sun) * 0.75 + 0.25) * step(0.0, sun.y);
        let foam = water.foam * (1.0 - 0.35 * shade) * (sunlight * lit + lamps + view.ambient);
        light = mix(light, foam, white);
    }
    // Water that ends does so softly.
    if behind.depth < SOFT_EDGE {
        light = mix(behind.light, light, smoothstep(0.0, SOFT_EDGE, behind.depth));
    }
    return vec4f(light, in.flow.w);
}

// The water from below: a round window to the sky, and around it a mirror of the depths.
@fragment
fn from_below(in: VertexOut) -> @location(0) vec4f {
    let away = length(in.place);
    let to_eye = -in.place / away;
    let sun = view.sun_direction;
    let ahead = normalize(in.place.xz + vec2f(1e-6, 0.0));
    let across = across_of(ahead);
    let foot = footprint(away, abs(to_eye.y));
    let side = across_of(water.wind);
    let far = select(1.0 - near_part(away), 1.0, IS_BODY);
    var slope = in.slope;
    var turned = water.rough - in.shown.xy - water.short_rough;
    let on_water = in.rest + water.corner;
    if far > 0.0 {
        let short = textureSampleGrad(short_slopes, wave_sampler, on_water / 1024.0 + 0.5, ahead * foot.x / 1024.0, across * foot.y / 1024.0);
        let left = far * held(0.52, max(in.shore.x, 0.0), in.reach);
        slope += (water.wind * short.x + side * short.y) * left;
        turned += max(short.zw - short.xy * short.xy, vec2f(0.0)) * left * left;
    }
    let ripples = textureSampleGrad(ripple_slopes, wave_sampler, on_water / 32.0, ahead * foot.x / 32.0, across * foot.y / 32.0);
    slope += water.wind * ripples.x + side * ripples.y;
    turned = max(turned + max(ripples.zw - ripples.xy * ripples.xy, vec2f(0.0)), vec2f(LEAST_ROUGH));
    let rough = 0.5 * (turned.x + turned.y);
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, sun, in.place);
    // The window to the sky ends where light is bent so much that none gets out. Slopes that
    // the pixel cannot show make its edge soft.
    let normal = normalize(vec3f(slope.x, -1.0, slope.y));
    let cosine = max(dot(normal, to_eye), 0.0);
    let soft = max(sqrt(rough) * sqrt(1.0 - cosine * cosine), 0.01);
    let open = smoothstep(-1.5, 1.5, (cosine - LAST_ANGLE) / soft);
    let level_part = -to_eye - normal * dot(-to_eye, normal);
    let steep = sqrt(max(1.0 - WATER_BENDS * WATER_BENDS * dot(level_part, level_part), 0.0004));
    var out = normalize(WATER_BENDS * level_part - normal * steep);
    out = normalize(vec3f(out.x, abs(out.y) + 1e-3, out.z));
    let window = open * (1.0 - mirrored(steep));
    // What it mirrors is the water farther down, in the light that is there.
    var back = reflect(-to_eye, normal);
    back = vec3f(back.x, -abs(back.y), back.z);
    let mirror = glow_along(back, 0.0, 2000.0, reached);
    var light = mix(mirror, sky_light_below(out, view.ambient), window);
    // Things over the water.
    if water.see > 0.0 {
        let shift = slope * 0.1;
        let clip = view.view_projection * vec4f(in.place + vec3f(shift.x, 0.0, shift.y) * min(away, 10.0), 1.0);
        let at = clamp(clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5, vec2f(0.0), vec2f(0.9999));
        let texel = vec2u(at * vec2f(water.pixels_x, water.pixels_y));
        if textureLoad(behind_depth, texel, 0) > 0.0 {
            light = mix(mirror, textureLoad(behind_color, texel, 0).rgb, window);
        }
    }
    // The sun, spread by all slopes of the pixel.
    if sun.y > 0.0 {
        let half_way = normalize(-(WATER_BENDS * to_eye + sun));
        if half_way.y < -0.05 {
            let wanted = half_way.xz / -half_way.y - slope;
            let many = exp(-0.5 * dot(wanted, wanted) / rough) / (TURN * rough);
            let up = -half_way.y;
            let bent = abs(WATER_BENDS * dot(to_eye, half_way) + dot(sun, half_way));
            let spread = abs(dot(sun, half_way) * dot(to_eye, half_way)) / max(abs(to_eye.y) * bent * bent, 1e-3);
            let glow = PI * (1.0 - mirrored(abs(dot(sun, half_way)))) * many * spread / (up * up * up * up);
            light += view.sun_color * reached * min(glow, 60.0);
        }
    }
    return vec4f(light, in.flow.w);
}

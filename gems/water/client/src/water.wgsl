// Draws the sea: a grid that the waves move, and the light of the sun and the sky on it.
// Needs `scene.wgsl` and the parts of the air.

struct Water {
    // The variance of the slopes of a real sea along the wind and across it.
    rough: vec2f,
    // The part of it that is in the picture of short waves.
    short_rough: vec2f,
    // The direction of the wind.
    wind: vec2f,
    // The camera in its sector.
    corner: vec2f,
    deep: vec3f,
    // The height of the water at rest, relative to the camera.
    level: f32,
    crest: vec3f,
    // How many waves there are, and how many of them are not in the picture of short ones.
    count: u32,
    long_count: u32,
    // One divided by the height that high waves reach.
    high: f32,
    // How wide a pixel is one metre away.
    pixel: f32,
    // See `Reach` in `select.rs`.
    root: f32,
    // See `foam.rs`.
    foam_scale: vec2f,
    foam_limit: vec2f,
    foam: vec3f,
}

// Longest first.
struct Wave {
    // How many times it fits into a metre.
    times: vec2f,
    // How far it has come at the camera, in turns.
    turn: f32,
    height: f32,
    // How far it moves the water to the side.
    aside: vec2f,
    size: f32,
    // How far it turns while foam lasts, in radians.
    late: f32,
}

struct Square {
    corner: vec2f,
    spacing: f32,
    range: f32,
}

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var<uniform> water: Water;
@group(1) @binding(2) var<storage, read> waves: array<Wave>;
@group(1) @binding(3) var<storage, read> squares: array<Square>;
@group(1) @binding(4) var shade_map: texture_2d<f32>;
@group(1) @binding(5) var shade_sampler: sampler;
@group(1) @binding(6) var short_slopes: texture_2d<f32>;
@group(1) @binding(7) var wave_sampler: sampler;
@group(1) @binding(8) var ripple_slopes: texture_2d<f32>;
@group(1) @binding(9) var foam_threads: texture_2d<f32>;

const SIDE = 17u;
const TURN = 6.28318531;
// Closer than this, the world is drawn flat, as the land is. Beyond, the sea goes down to
// where the sky ends.
const FLAT = 20000.0;
const EARTH = 6360000.0;
// Smaller slopes than these are always there. They keep the image of the sun from being a point.
const LEAST_ROUGH = 0.0015;
const LEAST_FACING = 0.03;
// As in `foam.rs`.
const RAGGED = 0.15;
const SOFT = vec2f(0.1, 0.5);
// Where the chance of foam is less, there is none.
const LEAST_FOAM = 0.004;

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
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) square_index: u32) -> VertexOut {
    let square = squares[square_index];
    let point = vec2u(index % SIDE, index / SIDE);
    var rest = square.corner + vec2f(point) * square.spacing;
    let far = length(vec3f(rest.x, water.level, rest.y));
    // Points that the next level does not have move onto those that it has.
    let morph = saturate((far / square.range - 0.85) / 0.14);
    rest -= vec2f(point & vec2u(1u)) * square.spacing * morph;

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
    var out: VertexOut;
    out.place = vec3f(
        rest.x + moved.x,
        water.level + height - round_away * round_away / (2.0 * EARTH),
        rest.y + moved.y,
    );
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.rest = rest;
    out.push = vec4f(push.xy * water.foam_scale, 1.0 - push.zw * water.foam_scale * water.foam_scale);
    let along_x = vec3f(1.0 + stretch.x, slope.x, stretch.z);
    let along_z = vec3f(stretch.z, slope.y, 1.0 + stretch.y);
    let normal = cross(along_z, along_x);
    out.slope = -normal.xz / max(normal.y, 0.05);
    // The last level has one pixel: the average of all ripples.
    out.shown = vec3f(shown + textureLoad(ripple_slopes, vec2i(0), 8).zw, height);
    return out;
}

fn across_of(way: vec2f) -> vec2f {
    return vec2f(-way.y, way.x);
}

// How long and wide a pixel is on the water, in metres. `facing` is the cosine to its normal.
fn footprint(away: f32, facing: f32) -> vec2f {
    let wide = away * water.pixel;
    return vec2f(wide / max(facing, 0.02), wide);
}

// How much of the short waves' light comes from the points of the grid. There are enough of
// them this close.
fn near_part(away: f32) -> f32 {
    return 1.0 - smoothstep(48.0, 96.0, away);
}

// What part of light a surface of water sends back, for the cosine to its normal.
fn mirrored(cosine: f32) -> f32 {
    let rest = 1.0 - saturate(cosine);
    let square = rest * rest;
    return 0.02 + 0.98 * square * square * rest;
}

// How much facets hide each other, for the slope of a ray and the variance along it.
fn hidden(cosine: f32, variance: f32) -> f32 {
    let steep = cosine / sqrt(max(2.0 * variance * (1.0 - cosine * cosine), 1e-8));
    if steep > 1.6 {
        return 0.0;
    }
    return (1.0 - 1.259 * steep + 0.396 * steep * steep) / (3.535 * steep + 2.181 * steep * steep);
}

// How much of a picture that repeats every `size` metres is shown at this distance. Before one
// can see that it repeats, it all goes into the roughness.
fn repeats(size: f32, away: f32) -> f32 {
    return smoothstep(0.03, 0.08, size / away);
}

// A picture of foam: the mean brightness in a pixel, and how much of all differences in
// brightness are inside the pixel, from 0 to 1.
fn foam_at(at: vec2f, along: vec2f, across: vec2f) -> vec2f {
    let found = textureSampleGrad(foam_threads, wave_sampler, at, along, across).rg;
    // Brightnesses are spread evenly from 0 to 1, which has a variance of 1/12.
    return vec2f(found.x, saturate(12.0 * (found.y - found.x * found.x)));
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
    let far = 1.0 - near_part(away);
    var slope = in.slope;
    var turned = water.rough - in.shown.xy - water.short_rough;
    if far > 0.0 {
        let at = (in.rest + water.corner) / 1024.0 + 0.5;
        let short = textureSampleGrad(short_slopes, wave_sampler, at, ahead * foot.x / 1024.0, across * foot.y / 1024.0);
        let clear = repeats(1024.0, away);
        slope += (water.wind * short.x + side * short.y) * far * clear;
        turned += max(short.zw - short.xy * short.xy * clear * clear, vec2f(0.0)) * far * far;
    }
    let at = (in.rest + water.corner) / 32.0;
    let ripples = textureSampleGrad(ripple_slopes, wave_sampler, at, ahead * foot.x / 32.0, across * foot.y / 32.0);
    let clear = repeats(32.0, away);
    slope += (water.wind * ripples.x + side * ripples.y) * clear;
    turned += max(ripples.zw - ripples.xy * ripples.xy * clear * clear, vec2f(0.0));
    turned = max(turned, vec2f(LEAST_ROUGH));
    let rough = turned.x * vec3f(water.wind * water.wind, water.wind.x * water.wind.y)
        + turned.y * vec3f(side * side, side.x * side.y);
    let rough_along = dot(ahead * ahead, rough.xy) + 2.0 * ahead.x * ahead.y * rough.z;

    // Between points of the grid, a crest can seem to face away from the eye that sees it.
    // Nothing would shine there, so it is turned until it faces the eye.
    let level = max(length(to_eye.xz), 1e-4);
    slope += ahead * max((LEAST_FACING - to_eye.y) / level - dot(slope, ahead), 0.0);

    // The sky in facets of three slopes that stand for all of them. Those to the side show
    // nearly the same sky.
    var mirror = vec3f(0.0);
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
        mirror += part * sky_light_below(way, view.ambient);
        sent_back += part;
        seen += area;
    }
    mirror /= max(seen, 1e-4);
    sent_back /= max(seen, 1e-4);

    let normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, sun, in.place);
    let sunlight = view.sun_color * reached;

    // The image of the sun: how many facets have the slope that sends it to the eye.
    let half_way = normalize(sun + to_eye);
    var glitter = 0.0;
    if sun.y > -0.02 && half_way.y > 0.01 {
        let wanted = -half_way.xz / half_way.y - slope;
        let size = rough.x * rough.y - rough.z * rough.z;
        let unlikely = (rough.y * wanted.x * wanted.x - 2.0 * rough.z * wanted.x * wanted.y
            + rough.x * wanted.y * wanted.y) / size;
        let many = exp(-0.5 * unlikely) / (TURN * sqrt(size));
        let eye_up = max(dot(normal, to_eye), 0.02);
        let to_sun = normalize(sun.xz + vec2f(1e-6, 0.0));
        let rough_sun = dot(to_sun * to_sun, rough.xy) + 2.0 * to_sun.x * to_sun.y * rough.z;
        let free = 1.0 + hidden(eye_up, rough_along) + hidden(max(dot(normal, sun), 0.02), rough_sun);
        let square = half_way.y * half_way.y;
        glitter = PI * mirrored(dot(half_way, to_eye)) * many / (4.0 * square * square * eye_up * free);
    }

    // What comes out of the water, and through crests that the sun is behind.
    let into = 1.0 - sent_back;
    var body = water.deep * (sunlight * max(sun.y, 0.0) + view.ambient);
    let through = pow(max(dot(sun, -to_eye), 0.0), 4.0) * pow(0.5 - 0.5 * dot(sun, normal), 3.0);
    let crest = saturate(in.shown.z * water.high) * through * 6.0;
    body += water.crest * sunlight * crest;

    var light = mirror + min(glitter, 200.0) * sunlight + into * body;

    // Foam. Waves that are too small to be shown leave a chance that there is some.
    let on_water = in.rest + water.corner;
    let patches = foam_at(on_water / 128.0, ahead * foot.x / 128.0, across * foot.y / 128.0);
    let ragged = (patches.x - 0.5) * sqrt(12.0 * RAGGED);
    let hidden_push = sqrt(max(in.push.zw, vec2f(0.0)) + RAGGED * patches.y + SOFT);
    let over = (in.push.xy + ragged - water.foam_limit) / hidden_push;
    // Most of the sea has none, and is done here. The chance starts from 0 there.
    let chance = max(1.0 / (1.0 + exp(-1.7 * over)) - LEAST_FOAM, vec2f(0.0));
    if max(chance.x, chance.y) > 0.0 {
        let threads = foam_at(on_water / 16.0, ahead * foot.x / 16.0, across * foot.y / 16.0);
        // What is fresh is thick, and what is left behind has holes.
        let fresh = covered(chance.x, threads);
        let thin = min(chance.y * 0.9, 0.5);
        let left = covered(thin, threads);
        let white = saturate(max(fresh * 0.95, left * 0.65));
        // Thin foam lets the water through, and bubbles have shade between them.
        let shade = mix(threads.x, 0.5 * max(chance.x, thin), threads.y);
        let lit = saturate(dot(normal, sun) * 0.8 + 0.2 * step(0.0, sun.y));
        let foam = water.foam * (1.0 - 0.45 * shade) * (sunlight * lit + view.ambient);
        light = mix(light, foam, white);
    }
    return vec4f(light, 1.0);
}

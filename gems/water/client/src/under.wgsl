// The picture of an eye that is under water, or half under it. Needs `deep.wgsl` and `sand.wgsl`.
//
// Two draws: the first takes light away, the second adds the light of the water. The line where
// the water cuts the picture comes from the very triangles that were drawn there.

struct Line {
    // How many triangles there are. If none, all of the picture is under water.
    count: u32,
    // How deep the eye is under the water around it, and under the water at rest.
    depth: f32,
    rest: f32,
    // The height of the eye in the world.
    height: f32,
    // How much more an eye under water sees, once it is used to the dark.
    gain: vec3f,
    // The way to the sun and two ways across it, as in `shafts.wgsl`.
    shafts: f32,
    sun: vec3f,
    // How far it is used to that.
    used: f32,
    first: vec3f,
    // Half of what `glass_heights` shows, in metres.
    glass: f32,
    second: vec3f,
    triangles: array<vec4f, 36>,
}

@group(2) @binding(0) var scene_depth: texture_depth_2d;
@group(2) @binding(1) var<uniform> line: Line;
@group(2) @binding(2) var shaft_table: texture_3d<f32>;
@group(2) @binding(3) var shaft_sampler: sampler;
// How high the water is around the camera, from `glass.wgsl`.
@group(2) @binding(7) var glass_heights: texture_2d<f32>;

// As in `under.rs` and `glass.rs`.
const PICTURE = 99u;
const GLASS_SIDE = 16.0;

// As in `shafts.wgsl`.
const SHAFT_TILTS = 48.0;
const SHAFT_SLICES = 24.0;
const SHAFTS_FAR = 40.0;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Out {
    let at = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return Out(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), at);
}

// How far a place on the glass of the camera is under the water, in metres.
fn how_deep(place: vec3f) -> f32 {
    if line.count == 0u {
        return 1.0;
    }
    if line.count == PICTURE {
        let at = clamp((place.xz / line.glass * 0.5 + 0.5) * GLASS_SIDE - 0.5, vec2f(0.0), vec2f(GLASS_SIDE - 1.0));
        let first = min(vec2i(at), vec2i(i32(GLASS_SIDE) - 2));
        let part = at - vec2f(first);
        let low = mix(textureLoad(glass_heights, first, 0).x, textureLoad(glass_heights, first + vec2i(1, 0), 0).x, part.x);
        let high = mix(textureLoad(glass_heights, first + vec2i(0, 1), 0).x, textureLoad(glass_heights, first + vec2i(1, 1), 0).x, part.x);
        return mix(low, high, part.y) - place.y;
    }
    var deep = -1.0;
    var closest = -1e9;
    for (var i = 0u; i < min(line.count, 12u); i++) {
        let a = line.triangles[i * 3u].xyz;
        let ab = line.triangles[i * 3u + 1u].xyz - a;
        let ac = line.triangles[i * 3u + 2u].xyz - a;
        let ap = place - a;
        let size = ab.x * ac.z - ab.z * ac.x;
        let u = (ap.x * ac.z - ap.z * ac.x) / size;
        let v = (ab.x * ap.z - ab.z * ap.x) / size;
        // The triangle that it is in, or the one that it is least outside of.
        let inside = min(min(u, v), 1.0 - u - v);
        if inside > closest {
            closest = inside;
            deep = a.y + u * ab.y + v * ac.y - place.y;
        }
    }
    return deep;
}

// How much more the eye sees, also under a cloud. `reached` is the part of the sun at the eye.
fn eye_gain(reached: f32) -> vec3f {
    let weights = vec3f(0.2126, 0.7152, 0.0722);
    let sun = dot(view.sun_color, weights) * max(view.sun_direction.y, 0.0);
    let sky = dot(view.ambient, weights);
    let less = (sun * reached + sky) / max(sun + sky, 1e-6);
    return line.gain * pow(max(less, 0.01), -0.6 * line.used);
}

fn reached_at_eye() -> f32 {
    return sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, vec3f(0.0));
}

struct Way {
    // The part of the pixel that is under water, and the dark edge of the water on the glass.
    under: f32,
    edge: f32,
    // The direction, and how long the light goes through water.
    direction: vec3f,
    long: f32,
}

fn way_of(in: Out) -> Way {
    let way = water.corner_way + water.across_way * in.at.x + water.down_way * in.at.y;
    let deep = how_deep(way * water.near);
    // In pixels.
    let from_line = deep / (water.near * water.pixel);
    let depth = textureLoad(scene_depth, vec2u(in.position.xy), 0);
    let stretch = length(way);
    let width = 0.004 / water.pixel;
    let edge = select(1.0 - smoothstep(0.0, width, abs(from_line)), 0.0, line.count == 0u);
    return Way(
        saturate(from_line + 0.5),
        edge,
        way / stretch,
        min(water.near / max(depth, 1e-9) * stretch, 2000.0),
    );
}

// The light that waves have gathered on the ground, for a pixel this wide and long. Where texels
// are larger than pixels, a smooth curve goes through 16 of them.
fn pattern_on(place: vec3f, depth: f32, along: vec2f, across: vec2f) -> f32 {
    let size = f32(textureDimensions(caustic_picture).x);
    let at = (place.xz + water.corner + line.sun.xz / line.sun.y * depth) / 32.0;
    let texels = size / 32.0 * max(length(along), length(across));
    // The sun is not a point, and small waves blur what is far below them.
    let blurred = max(0.01 * depth * size / 32.0, 1.0);
    var found = vec4f(0.0);
    if texels > 0.5 || blurred > 1.0 {
        let least = blurred / (size / 32.0);
        let grow_along = max(least / max(length(along), 1e-6), 1.0);
        let grow_across = max(least / max(length(across), 1e-6), 1.0);
        found = textureSampleGrad(caustic_picture, wave_sampler, at, along * grow_along / 32.0, across * grow_across / 32.0);
    }
    if texels < 1.0 && blurred < 2.0 {
        let texel = at * size - 0.5;
        let corner = floor(texel);
        let f = texel - corner;
        let g = 1.0 - f;
        let w0 = g * g * g / 6.0;
        let w1 = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
        let w3 = f * f * f / 6.0;
        let low = w0 + w1;
        let high = 1.0 - low;
        let start = (corner - 0.5 + w1 / low) / size;
        let end = (corner + 1.5 + w3 / high) / size;
        let smooth_one = low.y * (low.x * textureSampleLevel(caustic_picture, wave_sampler, start, 0.0)
            + high.x * textureSampleLevel(caustic_picture, wave_sampler, vec2f(end.x, start.y), 0.0))
            + high.y * (low.x * textureSampleLevel(caustic_picture, wave_sampler, vec2f(start.x, end.y), 0.0)
            + high.x * textureSampleLevel(caustic_picture, wave_sampler, end, 0.0));
        found = mix(smooth_one, found, max(smoothstep(0.5, 1.0, texels), blurred - 1.0));
    }
    return max(1.0 + layered(found, depth) * water.caustics, 0.0);
}

@fragment
fn take(in: Out) -> @location(0) vec4f {
    let way = way_of(in);
    if way.under <= 0.0 && way.edge <= 0.0 {
        discard;
    }
    let place = way.direction * way.long;
    let below = line.rest - place.y;
    var kept = exp(-water_takes() * way.long);
    let normal = cross(dpdx(place), dpdy(place));
    // The ground and things in the water have less light, and the pattern of the waves.
    let in_water = line.depth - place.y;
    if in_water > 0.05 && way.long < 200.0 {
        let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, place);
        // As on level ground, where a pixel is long. That does not jump at the edges of things.
        let wide = way.long * water.pixel;
        let ahead = normalize(way.direction.xz + vec2f(1e-6, 0.0));
        let long = wide / max(abs(way.direction.y), 0.05);
        let bright = pattern_on(place, max(below, 0.0), ahead * long, across_of(ahead) * wide);
        var light = light_at(below, reached, bright);
        if water.sand > 0.0 && way.long < 60.0 {
            let up = normal / max(length(normal), 1e-12);
            let sun = bright * dot(view.sun_color, vec3f(0.33)) * reached * max(view.sun_direction.y, 0.0);
            let part = sun / max(sun + dot(view.ambient, vec3f(0.33)), 1e-5);
            light *= sand_shade(place, up * sign(up.y), ahead, vec2f(long, wide), line.sun, part);
        }
        kept *= mix(vec3f(1.0), light, smoothstep(0.05, 0.3, in_water));
    }
    return vec4f(mix(vec3f(1.0), kept * eye_gain(reached_at_eye()), way.under) * (1.0 - 0.45 * way.edge), 1.0);
}

// What shafts add to the even light of the sun along a way, or take from it.
fn shafts_along(direction: vec3f, long: f32) -> vec3f {
    let cosine = clamp(dot(direction, line.sun), -1.0, 1.0);
    let turn = atan2(dot(direction, line.second), dot(direction, line.first)) / TURN;
    // The inverse of `tilt`.
    let part = acos(cosine) / PI;
    let from_sun = 0.5 - sin(asin(clamp(1.0 - 2.0 * part, -1.0, 1.0)) / 3.0);
    let far = sqrt(min(long / SHAFTS_FAR, 1.0)) * SHAFT_SLICES;
    let angles = f32(textureDimensions(shaft_table).x);
    let at = vec3f(turn + 0.5 / angles, (from_sun * (SHAFT_TILTS - 1.0) + 0.5) / SHAFT_TILTS, (far - 0.5) / SHAFT_SLICES);
    let near = min(far * far, 1.0);
    return textureSampleLevel(shaft_table, shaft_sampler, at, 0.0).rgb * near;
}

@fragment
fn give(in: Out) -> @location(0) vec4f {
    let way = way_of(in);
    if way.under <= 0.0 {
        discard;
    }
    let reached = reached_at_eye();
    let depth = max(line.rest, 0.0);
    // To the surface at most, also where the picture has nothing.
    let surface = max(line.depth, 0.0) + 2.0 / water.high;
    let long = select(way.long, min(way.long, surface / max(way.direction.y, 1e-3)), way.direction.y > 0.0);
    var shine = light_along(way.direction, depth, long, reached);
    if line.shafts > 0.0 {
        let once = beam(reached) * phase(dot(way.direction, line.sun)) * 0.5;
        shine += water.glow * water_takes() * once * shafts_along(way.direction, long);
    }
    return vec4f(max(shine, vec3f(0.0)) * eye_gain(reached) * way.under, 0.0);
}

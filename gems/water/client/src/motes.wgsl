// Small things that float in the water: a formula of place and time. Needs `under.wgsl`.
//
// They fill a cube that repeats, and the camera sees the part of it that is around it. All
// have a soft edge and are at least a pixel wide. Smaller ones get fainter and not smaller, so
// they do not flicker.

const MANY = 4096u;
const LARGE = 1024u;

struct Mote {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) color: vec3f,
    @location(2) @interpolate(flat) away: f32,
}

// Three numbers from 0 to 1.
fn chance_of(index: u32) -> vec3f {
    var n = vec3u(index * 1664525u + 1013904223u, index * 22695477u + 1u, index * 1103515245u + 12345u);
    n ^= n >> vec3u(16u);
    n *= 0x45d9f3bu;
    n ^= n >> vec3u(16u);
    n *= 0x45d9f3bu;
    n ^= n >> vec3u(16u);
    return vec3f(n >> vec3u(8u)) / 16777216.0;
}

@vertex
fn mote(@builtin(vertex_index) corner: u32, @builtin(instance_index) index: u32) -> Mote {
    var out: Mote;
    out.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let is_large = index >= MANY;
    let side = select(4.0, 16.0, is_large);
    let chance = chance_of(index);
    let other = chance_of(index + 77777u);
    // Whole numbers of turns fit into the time after which all begins again.
    let second = TURN / 3276.8;
    let turns = floor(vec3f(500.0) + other * 700.0) * second * water.time;
    let sway = sin(turns + chance.zxy * TURN) * vec3f(0.05, 0.025, 0.05);
    let sinks = -floor(1.0 + other.x * 6.0) * 16.0 / 3276.8 * water.time;
    let drift = vec3f(0.0, sinks, 0.0);
    let eye = vec3f(water.corner.x, line.height, water.corner.y);
    let place = (fract((chance * side + drift + sway - eye) / side + 0.5) - 0.5) * side;
    let away = length(place);
    // Where the cube ends, and right before the glass.
    let shown = (1.0 - smoothstep(0.36 * side, 0.49 * side, away)) * smoothstep(0.12, 0.35, away);
    let clip = view.view_projection * vec4f(place, 1.0);
    let depth = line.depth - place.y;
    if shown <= 0.0 || clip.w < 0.05 || depth < 0.05 {
        return out;
    }
    // Half of a tenth of a millimetre up to a few.
    let size = (0.0004 + 0.0011 * other.y * other.y * other.y) * select(1.0, 2.4, is_large);
    let pixel = away * water.pixel;
    // Those close to the glass are out of focus.
    let blur = 0.0011 * abs(1.0 - away / 1.6) / max(away, 0.3);
    let wide = sqrt(size * size + blur * blur * away * away + 1.2 * pixel * pixel);
    let part = size * size / (wide * wide);
    var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0));
    let square = corners[corner];
    let glass = square * wide * 2.0 / water.pixel / vec2f(water.pixels_x, water.pixels_y) * 2.0;
    out.position = vec4f(clip.xy + glass, clip.z, clip.w);
    out.at = square;
    out.away = clip.w;
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, vec3f(0.0));
    let direction = place / away;
    let at = (place.xz + water.corner + line.sun.xz / line.sun.y * depth) / 32.0;
    let bright = max(1.0 + layered(textureSampleLevel(caustic_picture, wave_sampler, at, 2.5), depth), 0.0);
    let sun = beam(reached) * bright * exp(-beam_takes() * depth) * min(phase(dot(direction, line.sun)), 5.0);
    let around = (beam(reached) + view.ambient) * exp(-depth_takes() * depth);
    out.color = (sun * 0.5 + around * 0.5) * 0.5 * part * shown * exp(-water_takes() * away) * line.gain;
    return out;
}

@fragment
fn mote_light(in: Mote) -> @location(0) vec4f {
    let far = dot(in.at, in.at);
    if far >= 1.0 {
        discard;
    }
    let there = water.near / max(textureLoad(scene_depth, vec2u(in.position.xy), 0), 1e-9);
    let before = smoothstep(0.0, 0.05, there - in.away);
    let soft = (1.0 - far) * (1.0 - far);
    // Where the water cuts the picture, those over the line are not there.
    let at = in.position.xy / vec2f(water.pixels_x, water.pixels_y);
    let way = water.corner_way + water.across_way * at.x + water.down_way * at.y;
    let under = saturate(how_deep(way * water.near) / (water.near * water.pixel) + 0.5);
    return vec4f(in.color * soft * before * under, 0.0);
}

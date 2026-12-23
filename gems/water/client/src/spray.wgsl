// Short, low trajectories over the advancing wash. The foam stays on the
// surface and only individual droplets can separate from it.

@group(2) @binding(0) var depths: texture_depth_2d;

struct SprayVertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    // Where in the picture of foam, and how much of it is there. Drops have none.
    @location(2) foam: vec3f,
}

// The first pieces are lumps of water and air that tear, and the others are drops.
const LUMPS = 14u;

// A fixed sequence for a place and a wave, independent of draw order and time.
fn scatter(seed: u32) -> vec4f {
    var x = seed + vec4u(1u, 2u, 3u, 4u) * 0x9E3779B9u;
    x = (x ^ (x >> vec4u(16u))) * 0x85EBCA6Bu;
    x = (x ^ (x >> vec4u(13u))) * 0xC2B2AE35u;
    return vec4f(x ^ (x >> vec4u(16u))) / 4294967296.0;
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) impact: vec4f,
    @location(1) towards: vec2f, @location(2) packed: u32, @location(3) seed: u32) -> SprayVertex {
    var out: SprayVertex;
    out.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let piece = index / 6u;
    let drop = scatter(seed ^ ((piece + 1u) * 0x27D4EB2Du));
    let start = scatter(seed ^ ((piece + 1u) * 0xD1B54A35u));
    let power = unpack4x8unorm(packed);
    let delay = 0.38 * start.x;
    let age = impact.w - delay;
    let is_lump = piece < LUMPS;
    let up = 5.0 * power.y * select(0.5 + 0.7 * drop.x, 0.4 + 0.5 * drop.x, is_lump);
    if age <= 0.0 || age * 9.81 >= 2.0 * up {
        return out;
    }

    // Move the source along with the wash during release. The return time is
    // relative to the inclined beach so that drops fall into the moving water.
    let grade = 0.25 * power.w;
    let speed = 4.0 * power.x;
    let along = speed * (0.73 + 0.56 * drop.y);
    let across = (0.82 * speed + 0.7 * up) * (drop.z - 0.5);
    let side = across_of(towards);
    let velocity = towards * along + side * across;
    let offset = towards * (speed * delay * 0.95) + side * ((start.y - 0.5) * 0.57);
    let travel = offset + age * (velocity + age * 0.18 * water.wind);
    let rise = dot(travel, towards) * grade + age * (up - 4.905 * age);
    let point = impact.xyz + vec3f(travel.x, rise, travel.y);
    let distance_to_eye = length(point);
    let phase = age * 9.81 / (2.0 * up);
    let life = smoothstep(0.0, 0.14, phase) * (1.0 - smoothstep(0.62, 1.0, phase));

    let right = normalize(water.across_way);
    let top = -normalize(water.down_way);
    let axis = vec3f(velocity.x, up + grade * along - 9.81 * age, velocity.y);
    let projected = vec2f(dot(axis, right), dot(axis, top));
    let projected_length = length(projected);
    let dir = select(vec2f(0.0, 1.0), projected / max(projected_length, 1e-5), projected_length > 1e-5);
    let long = right * dir.x + top * dir.y;
    let short = right * dir.y - top * dir.x;
    // Larger beads break off close to the surface. A short exposure stretches
    // each drop along its projected velocity. Preserve subpixel brightness.
    var radius = mix(0.0014, 0.0075, drop.w * drop.w * drop.w) * (1.25 - 0.5 * drop.x);
    var streak = radius + 0.0026 * projected_length;
    if is_lump {
        // They spread as they fly.
        radius = (0.03 + 0.09 * drop.w * drop.w) * (0.7 + 1.2 * power.y) * (0.6 + 1.7 * phase);
        streak = radius * (1.0 + 0.45 * min(projected_length, 3.0));
    }
    let least = water.pixel * distance_to_eye * 0.85;
    let wide = max(radius, least);
    let tall = max(streak, least);
    let opacity = life * power.z * water.spray * smoothstep(0.42, 1.15, distance_to_eye)
        * (radius * streak) / (wide * tall);
    if opacity < 0.003 {
        return out;
    }
    let corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
        vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let uv = corners[index % 6u];
    let place = point + short * (wide * uv.x) + long * (tall * uv.y);
    out.position = view.view_projection * vec4f(place, 1.0);
    out.uv = uv;
    let sun = view.sun_direction;
    // The same as for foam in `water.wgsl`.
    let light = max(view.ambient, sky_light_from(point, vec3f(0.0, 1.0, 0.0), view.ambient, 1.0))
        + view.sun_color * (0.5 + 0.5 * max(0.0, sun.y)) * step(0.0, sun.y)
        * sun_reaches(shade_map, shade_sampler, view.shade, sun, point);
    let color = water.foam * mix(light, vec3f(dot(light, vec3f(0.21, 0.72, 0.07))), 0.6);
    out.color = vec4f(color * (0.84 + 0.48 * start.z), saturate(opacity));
    if is_lump {
        out.foam = vec3f(start.zw + uv * vec2f(wide, tall) / 1.1, 0.85 * (1.0 - 0.8 * phase));
    }
    return out;
}

@fragment
fn fragment(in: SprayVertex) -> @location(0) vec4f {
    let uv = in.uv;
    let radius = dot(uv, uv);
    var part = 1.0 - smoothstep(0.12, 1.0, radius);
    let holes = textureSample(foam_threads, wave_sampler, in.foam.xy).x;
    if in.foam.z > 0.0 {
        // Thin at the rim, with holes that grow.
        part = 0.27 * smoothstep(0.0, 0.75, in.foam.z * (1.15 - radius) - 0.55 * holes) * (1.0 - smoothstep(0.35, 1.0, radius));
    }
    // Fade at intersections with the wash and sand. Depth is reversed.
    let depth = textureLoad(depths, vec2i(in.position.xy), 0);
    let gap = water.near / max(depth, 1e-8) - 1.0 / in.position.w;
    let soft = 0.025;
    return vec4f(in.color.rgb, in.color.a * part * smoothstep(0.0, soft, gap));
}

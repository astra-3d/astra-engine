// The picture of an eye that is under water, or half under it. Needs `through.wgsl`.
//
// Two draws: the first takes light away, the second adds the light of the water. The line where
// the water cuts the picture comes from the very triangles that were drawn there.

struct Line {
    // How many triangles there are. If none, all of the picture is under water.
    count: u32,
    // How deep the eye is under the water at rest around it.
    depth: f32,
    padding: vec2f,
    triangles: array<vec4f, 36>,
}

@group(2) @binding(0) var scene_depth: texture_depth_2d;
@group(2) @binding(1) var<uniform> line: Line;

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

@fragment
fn take(in: Out) -> @location(0) vec4f {
    let way = way_of(in);
    if way.under <= 0.0 && way.edge <= 0.0 {
        discard;
    }
    let place = way.direction * way.long;
    let below = line.depth - place.y;
    var kept = exp(-water.absorb * way.long);
    // The ground and things in the water have less light, and the pattern of the waves.
    if below > 0.05 && way.long < 200.0 {
        let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, place);
        kept *= wet(vec3f(1.0), place, below, reached);
    }
    return vec4f(mix(vec3f(1.0), kept, way.under) * (1.0 - 0.45 * way.edge), 1.0);
}

@fragment
fn give(in: Out) -> @location(0) vec4f {
    let way = way_of(in);
    if way.under <= 0.0 {
        discard;
    }
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, vec3f(0.0));
    let up = way.direction.y > 0.0;
    let long = select(way.long, min(way.long, max(line.depth, 0.0) / max(way.direction.y, 1e-3)), up);
    var shine = glow_along(way.direction, max(line.depth, 0.0), long, reached);

    // Shafts of light: the pattern of the waves, seen from the side.
    if water.shafts > 0.0 && view.sun_direction.y > 0.05 {
        var bright = 0.0;
        var all = 1e-3;
        for (var i = 0; i < 16; i++) {
            let at = (f32(i) + 0.5) / 16.0;
            let far = 0.4 + 22.0 * at * at;
            let place = way.direction * far;
            // The last step fades out, so that things in the water cut no edge into it.
            let weight = at * smoothstep(0.0, 1.0 + 0.2 * far, long - far);
            let depth = line.depth - place.y;
            // Blurred more where steps are longer.
            bright += (caustic_like(place.xz, depth, 0.03 + 0.12 * at, clamp(depth, 3.0, 11.0)) - 1.0) * weight;
            all += weight;
        }
        let to_sun = max(dot(way.direction, sun_in_water()), 0.0);
        let strength = water.shafts * reached * smoothstep(0.05, 0.3, view.sun_direction.y);
        let less = exp(-0.08 * max(line.depth, 0.0));
        shine *= max(1.0 + bright / all * strength * less * (0.6 + 1.4 * to_sun * to_sun), 0.35);
    }
    return vec4f(shine * way.under, 0.0);
}

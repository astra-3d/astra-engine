// Shows the picture for reflections in all directions of the screen.

struct Mirror {
    corner: vec3f,
    across: vec3f,
    down: vec3f,
    place: vec3f,
    spread: f32,
    mode: u32,
}

@group(1) @binding(0) var<uniform> mirror: Mirror;

struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) place: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOut {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return VertexOut(vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0), corner);
}

fn light(direction: vec3f, spread: f32) -> vec3f {
    if (mirror.mode & 1u) != 0u {
        return sky_light_from(mirror.place, direction, vec3f(0.0), spread);
    }
    if spread > 0.0 {
        return sky_light_below_blurred(direction, vec3f(0.0), spread);
    }
    return sky_light_below(direction, vec3f(0.0));
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let direction = normalize(mirror.corner + mirror.across * in.place.x + mirror.down * in.place.y);
    if (mirror.mode & 2u) == 0u {
        return vec4f(light(direction, mirror.spread), 1.0);
    }
    // An even circle of sharp directions. Below the horizon the sky is mirrored.
    let side = normalize(cross(direction, vec3f(0.31, 0.2, 0.93)));
    let other = cross(direction, side);
    var sum = vec3f(0.0);
    for (var i = 0; i < 1000; i++) {
        let out = sqrt((f32(i) + 0.5) / 1000.0) * mirror.spread;
        let turn = f32(i) * 2.39996323;
        var way = direction * cos(out) + (side * cos(turn) + other * sin(turn)) * sin(out);
        way.y = abs(way.y);
        sum += light(way, 0.0);
    }
    return vec4f(sum / 1000.0, 1.0);
}

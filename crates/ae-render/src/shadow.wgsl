// How much sunlight gets past the things of the scene. `shadow.rs` explains it.

struct Shadows {
    // From places relative to the camera to each level: 0 to 1 along x and y, and a depth of 1
    // next to the sun.
    levels: array<mat4x4f, 4>,
    // How wide a texel of each is, in metres.
    texels: vec4f,
    // 0 without shadows.
    count: u32,
}

// How much a level counts for a place: 1 well inside, 0 at the edge and outside. This goes by the
// camera and not by the middle of the level, which moves in jumps.
fn shadow_inside(level: mat4x4f, place: vec3f) -> f32 {
    let way = abs((level * vec4f(place, 0.0)).xy);
    return saturate((0.44 - max(way.x, way.y)) / 0.06);
}

// Nine texels, weighted, with four looks at the map.
fn shadow_at(map: texture_depth_2d_array, compare: sampler_comparison, at: vec3f, level: u32) -> f32 {
    let texel = 1.0 / vec2f(textureDimensions(map).xy);
    var sum = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let side = vec2f(f32(i & 1u), f32(i >> 1u)) - 0.5;
        sum += textureSampleCompareLevel(map, compare, at.xy + side * texel, level, at.z);
    }
    return sum * 0.25;
}

// The part of the sunlight that gets to a surface at a place relative to the camera.
fn sun_shadow(map: texture_depth_2d_array, compare: sampler_comparison, shadows: Shadows, sun: vec3f, place: vec3f, normal: vec3f) -> f32 {
    let facing = dot(normal, sun);
    if shadows.count == 0u || facing <= 0.0 {
        // What is turned away gets no light anyway.
        return 1.0;
    }
    var lit = 0.0;
    var left = 1.0;
    for (var i = 0u; i < shadows.count; i++) {
        let much = shadow_inside(shadows.levels[i], place) * left;
        if much <= 0.0 {
            continue;
        }
        // A little away from the surface, or it would lie in its own shadow.
        let away = normal * (1.6 * sqrt(1.0 - facing * facing) + 0.3) + sun * 0.7;
        let at = (shadows.levels[i] * vec4f(place + away * shadows.texels[i], 1.0)).xyz;
        lit += much * shadow_at(map, compare, at, i);
        left -= much;
        if left <= 0.001 {
            break;
        }
    }
    // Beyond the last level there are none.
    return lit + left;
}

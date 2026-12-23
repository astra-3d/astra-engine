// What lies behind the water, as it was drawn before. Needs `through.wgsl`.

@group(2) @binding(0) var behind_color: texture_2d<f32>;
@group(2) @binding(1) var behind_depth: texture_depth_2d;

struct Behind {
    light: vec3f,
    // The part of `light` that gets to the surface.
    through: vec3f,
    // How deep the water is there, in metres.
    depth: f32,
}

// The place that a pixel shows behind the water, relative to the camera.
fn place_behind(pixel: vec2f, depth: f32) -> vec3f {
    let at = pixel / vec2f(water.pixels_x, water.pixels_y);
    return (water.corner_way + water.across_way * at.x + water.down_way * at.y) * (water.near / depth);
}

// `place` is on the water, `ahead` its distance along the view.
fn behind_water(pixel: vec2f, place: vec3f, ahead: f32, slope: vec2f, reached: f32) -> Behind {
    let depth = textureLoad(behind_depth, vec2u(pixel), 0);
    // Nothing is there, or it is so far down that nothing of it is seen.
    let length_in = water.near / max(depth, 1e-9) - ahead;
    let least = min(water.absorb.x, min(water.absorb.y, water.absorb.z));
    if depth <= 0.0 || length_in * least > 6.0 {
        return Behind(vec3f(0.0), vec3f(0.0), 1e6);
    }
    var found = place_behind(pixel, depth);
    let deep = max(place.y - found.y, 0.0);
    var color = textureLoad(behind_color, vec2u(pixel), 0).rgb;
    // Waves shift what one sees. Level water would do so too, but nobody misses that, and it
    // would need what is outside of the picture.
    let bent = found + vec3f(slope.x, 0.0, slope.y) * -0.25 * min(deep, 6.0);
    let clip = view.view_projection * vec4f(bent, 1.0);
    let at = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    if deep > 0.02 && clip.w > 0.0 && all(at > vec2f(0.0)) && all(at < vec2f(1.0)) {
        let size = vec2f(water.pixels_x, water.pixels_y);
        // Between pixels, so that the picture glides and does not jump.
        let there = at * size - 0.5;
        let corner = floor(there);
        let part = there - corner;
        var sum = vec3f(0.0);
        var heights = 0.0;
        var weights = 0.0;
        for (var i = 0; i < 4; i++) {
            let step = vec2f(f32(i & 1), f32(i >> 1));
            let texel = clamp(corner + step, vec2f(0.0), size - 1.0);
            let other = textureLoad(behind_depth, vec2u(texel), 0);
            let place_there = place_behind(texel + 0.5, max(other, 1e-9));
            // Things in front of the water, or above it, are not in it.
            if other > 0.0 && place_there.y < place.y {
                let weight = mix(1.0 - part.x, part.x, step.x) * mix(1.0 - part.y, part.y, step.y);
                sum += textureLoad(behind_color, vec2u(texel), 0).rgb * weight;
                heights += place_there.y * weight;
                weights += weight;
            }
        }
        let trust = smoothstep(0.2, 0.8, weights);
        if weights > 0.0 {
            color = mix(color, sum / weights, trust);
            found = mix(found, vec3f(bent.x, heights / weights, bent.z), trust);
        }
    }
    let under = max(place.y - found.y, 0.0);
    let light = wet(color, found, under, reached);
    let way = length(found - place);
    return Behind(light, exp(-water.absorb * way), deep);
}

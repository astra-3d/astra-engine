// What lies behind the water, as it was drawn before. Needs `through.wgsl`.

@group(2) @binding(0) var behind_color: texture_2d<f32>;
@group(2) @binding(1) var behind_depth: texture_depth_2d;
@group(2) @binding(2) var behind_sampler: sampler;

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
    let shift = slope * -0.25 * min(deep, 6.0);
    // Less than half a pixel is not seen. That is most of the thin water on a beach.
    let unseen = 0.5 * water.pixel * ahead;
    let bent = found + vec3f(shift.x, 0.0, shift.y);
    let clip = view.view_projection * vec4f(bent, 1.0);
    let at = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    if dot(shift, shift) > unseen * unseen && clip.w > 0.0 && all(at > vec2f(0.0)) && all(at < vec2f(1.0)) {
        let size = vec2f(water.pixels_x, water.pixels_y);
        // Between pixels, so that the picture glides and does not jump.
        let there = clamp(at * size - 0.5, vec2f(0.0), size - 1.0);
        let corner = min(floor(there), size - 2.0);
        let part = there - corner;
        // Around the point in the middle of the four: the lower left one first, then around.
        let depths = textureGather(behind_depth, behind_sampler, (corner + 1.0) / size);
        let steps_x = vec4f(0.0, 1.0, 1.0, 0.0);
        let steps_y = vec4f(1.0, 1.0, 0.0, 0.0);
        let far = water.near / max(depths, vec4f(1e-9));
        let ways = water.corner_way.y + water.across_way.y * ((corner.x + 0.5 + steps_x) / size.x)
            + water.down_way.y * ((corner.y + 0.5 + steps_y) / size.y);
        let heights = ways * far;
        // Things in front of the water, or above it, are not in it.
        let is_in = (depths > vec4f(0.0)) & (heights < vec4f(place.y));
        let shares = mix(vec4f(1.0 - part.x), vec4f(part.x), steps_x) * mix(vec4f(1.0 - part.y), vec4f(part.y), steps_y);
        let weights = select(vec4f(0.0), shares, is_in);
        let weight = dot(weights, vec4f(1.0));
        let trust = smoothstep(0.2, 0.8, weight);
        if trust > 0.0 {
            var sum: vec3f;
            if all(is_in) {
                sum = textureSampleLevel(behind_color, wave_sampler, (there + 0.5) / size, 0.0).rgb;
            } else {
                let first = vec2u(corner);
                sum = textureLoad(behind_color, first + vec2u(0u, 1u), 0).rgb * weights.x
                    + textureLoad(behind_color, first + vec2u(1u, 1u), 0).rgb * weights.y
                    + textureLoad(behind_color, first + vec2u(1u, 0u), 0).rgb * weights.z
                    + textureLoad(behind_color, first, 0).rgb * weights.w;
                sum /= weight;
            }
            color = mix(color, sum, trust);
            found = mix(found, vec3f(bent.x, dot(heights, weights) / weight, bent.z), trust);
        }
    }
    let under = max(place.y - found.y, 0.0);
    let light = wet(color, found, under, reached);
    let way = length(found - place);
    return Behind(light, exp(-water.absorb * way), deep);
}

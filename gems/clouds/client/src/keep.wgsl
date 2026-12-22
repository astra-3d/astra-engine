// Puts the new rays into the picture that is kept from frame to frame.

@group(1) @binding(6) var new_color: texture_2d<f32>;
@group(1) @binding(7) var new_ways: texture_2d<f32>;
@group(1) @binding(8) var old_color: texture_2d<f32>;
@group(1) @binding(9) var old_ways: texture_2d<f32>;
@group(1) @binding(10) var color_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(11) var ways_out: texture_storage_2d<rgba16float, write>;

// One run for each ray, which fills the 2 x 2 pixels around it.
@compute @workgroup_size(8, 8)
fn keep(@builtin(global_invocation_id) id: vec3u) {
    let rays = vec2i(textureDimensions(new_color));
    let ray = vec2i(id.xy);
    if any(ray >= rays) {
        return;
    }
    let size = textureDimensions(color_out);
    let fresh = textureLoad(new_color, ray, 0);
    let ways = textureLoad(new_ways, ray, 0);
    // What is kept has to look like the new rays around it. Rays that end at something else,
    // like the sky next to a mountain, tell nothing.
    var count = 1.0;
    var sum = fresh;
    var squares = fresh * fresh;
    for (var i = 0; i < 9; i++) {
        if i != 4 {
            let next = clamp(ray + vec2i(i % 3, i / 3) - 1, vec2i(0), rays - 1);
            let limit = textureLoad(new_ways, next, 0).w;
            if max(limit, ways.w) < 2.0 * min(limit, ways.w) {
                let texel = textureLoad(new_color, next, 0);
                sum += texel;
                squares += texel * texel;
                count += 1.0;
            }
        }
    }
    let mean = sum / count;
    let spread = sqrt(max(squares / count - mean * mean, vec4f(0.0))) * 2.0 + 0.004 * mean;

    for (var i = 0u; i < 4u; i++) {
        let corner = vec2u(i & 1u, i >> 1u);
        let pixel = id.xy * 2u + corner;
        if any(pixel >= size) {
            continue;
        }
        var color = fresh;
        let place = (vec2f(pixel) + 0.5) / vec2f(size);
        let last = place_before(place, ways.y);
        var is_found = clouds.is_kept != 0u && all(last > vec2f(0.0)) && all(last < vec2f(1.0));
        if is_found {
            let there = textureLoad(old_ways, vec2i(last * vec2f(size)), 0);
            // If not, something solid was in the way there, and no longer is.
            is_found = there.w >= min(ways.w, ways.z) * 0.9;
        }
        let is_new = all(corner == clouds.offset);
        if is_found {
            let old = sharp(last, vec2f(size));
            color = clamp(old, mean - spread, mean + spread);
            if is_new {
                color = mix(color, fresh, 0.12);
            }
        } else if !is_new && count == 9.0 {
            // The new rays are in one corner of their 2 x 2 pixels.
            let at = (vec2f(pixel) - vec2f(clouds.offset)) * 0.5 + 0.5;
            color = textureSampleLevel(new_color, smooth_sampler, at / vec2f(rays), 0.0);
        }
        textureStore(color_out, pixel, color);
        textureStore(ways_out, pixel, ways);
    }
}

// The last picture between its pixels. The usual way to read there would blur a little more
// in every frame. This is a Catmull-Rom filter without its corners, which hardly count.
fn sharp(place: vec2f, size: vec2f) -> vec4f {
    let at = place * size;
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (middle - 1.0) / size;
    let p12 = (middle + w2 / w12) / size;
    let p3 = (middle + 2.0) / size;
    let parts = vec4f(w12.x * w0.y, w0.x * w12.y, w3.x * w12.y, w12.x * w3.y);
    let main = w12.x * w12.y;
    let sum = textureSampleLevel(old_color, smooth_sampler, p12, 0.0) * main
        + textureSampleLevel(old_color, smooth_sampler, vec2f(p12.x, p0.y), 0.0) * parts.x
        + textureSampleLevel(old_color, smooth_sampler, vec2f(p0.x, p12.y), 0.0) * parts.y
        + textureSampleLevel(old_color, smooth_sampler, vec2f(p3.x, p12.y), 0.0) * parts.z
        + textureSampleLevel(old_color, smooth_sampler, vec2f(p12.x, p3.y), 0.0) * parts.w;
    return max(sum / (main + dot(parts, vec4f(1.0))), vec4f(0.0));
}

// Where a piece of cloud was on the last picture. `away` is in kilometres.
fn place_before(place: vec2f, away: f32) -> vec2f {
    let before = normalize(ray_through(place)) * away * 1000.0 + clouds.moved;
    let across = clouds.last_across;
    let down = clouds.last_down;
    let forward = clouds.last_corner + (across + down) * 0.5;
    let deep = dot(before, forward) / dot(forward, forward);
    if deep <= 0.0 {
        return vec2f(-1.0);
    }
    let q = before / deep - clouds.last_corner;
    return vec2f(dot(q, across) / dot(across, across), dot(q, down) / dot(down, down));
}

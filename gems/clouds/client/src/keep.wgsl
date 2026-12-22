// Puts the new rays into the picture that is kept from frame to frame.

@group(1) @binding(7) var new_color: texture_2d<f32>;
@group(1) @binding(8) var new_ways: texture_2d<f32>;
@group(1) @binding(9) var old_color: texture_2d<f32>;
@group(1) @binding(10) var old_ways: texture_2d<f32>;
@group(1) @binding(11) var color_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(12) var ways_out: texture_storage_2d<rgba16float, write>;

// One run for each ray, which fills the cell around it.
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
    textureStore(ways_out, ray, ways);
    // The rays around. Those that end at something else, like the sky next to a mountain, tell
    // nothing.
    var colors: array<vec4f, 9>;
    var nears: array<f32, 9>;
    var fits: array<f32, 9>;
    var count = 0.0;
    var hidden = 0.0;
    for (var i = 0; i < 9; i++) {
        let next = clamp(ray + vec2i(i % 3, i / 3) - 1, vec2i(0), rays - 1);
        let there = textureLoad(new_ways, next, 0);
        colors[i] = textureLoad(new_color, next, 0);
        nears[i] = 1.0 / max(there.y, 0.001);
        fits[i] = select(0.0, 1.0, max(there.w, ways.w) < 2.0 * min(there.w, ways.w));
        count += fits[i];
        hidden += fits[i] * (1.0 - colors[i].a);
    }
    let is_empty = hidden < 1e-4;

    let cell = clouds.cell;
    for (var i = 0u; i < cell * cell; i++) {
        let corner = vec2u(i % cell, i / cell);
        let pixel = id.xy * cell + corner;
        if any(pixel >= size) {
            continue;
        }
        if is_empty {
            textureStore(color_out, pixel, vec4f(0.0, 0.0, 0.0, 1.0));
            continue;
        }
        // What the rays say about this pixel. Their shares change smoothly from one pixel to
        // the next, also from cell to cell. Otherwise edges would tear when things move.
        let f = (vec2f(corner) + 0.5) / f32(cell);
        let x = vec3f(0.5 * (1.0 - f.x) * (1.0 - f.x), 0.5 + f.x - f.x * f.x, 0.5 * f.x * f.x);
        let y = vec3f(0.5 * (1.0 - f.y) * (1.0 - f.y), 0.5 + f.y - f.y * f.y, 0.5 * f.y * f.y);
        var sum = vec4f(0.0);
        var squares = vec4f(0.0);
        var weight = 0.0;
        var near = 0.0;
        var clouded = 0.0;
        for (var j = 0; j < 9; j++) {
            let share = x[j % 3] * y[j / 3] * fits[j];
            sum += colors[j] * share;
            squares += colors[j] * colors[j] * share;
            weight += share;
            near += nears[j] * share * (1.0 - colors[j].a);
            clouded += share * (1.0 - colors[j].a);
        }
        let mean = sum / weight;
        let spread = sqrt(max(squares / weight - mean * mean, vec4f(0.0))) * 2.0 + 0.004 * mean;
        let away = select(clouded / max(near, 1e-9), ways.y, clouded < 1e-5);

        let from_ray = vec2f(corner) - vec2f(clouds.offset);
        // Between the new rays, if they belong together.
        var color = fresh;
        if count == 9.0 {
            let at = (vec2f(ray) + 0.5 + from_ray / f32(cell)) / vec2f(rays);
            color = textureSampleLevel(new_color, smooth_sampler, at, 0.0);
        }
        let last = place_before((vec2f(pixel) + 0.5) / vec2f(size), away);
        var is_found = clouds.is_kept != 0u && all(last > vec2f(0.0)) && all(last < vec2f(1.0));
        if is_found {
            let there = textureLoad(old_ways, vec2i(last * vec2f(rays)), 0);
            // If not, something solid was in the way there, and no longer is.
            is_found = there.w >= min(ways.w, ways.z) * 0.9;
        }
        if is_found {
            let old = clamp(sharp(last, vec2f(size)), mean - spread, mean + spread);
            // The closer a pixel is to its ray, the more the ray says about it.
            let part = select(0.02 + 0.0625 * f32(cell) * exp(-dot(from_ray, from_ray)), 0.12, cell == 1u);
            color = mix(old, color, part);
        }
        textureStore(color_out, pixel, color);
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

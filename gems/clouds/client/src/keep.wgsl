// Puts the new rays into the picture that is kept from frame to frame.

@group(1) @binding(7) var new_color: texture_2d<f32>;
@group(1) @binding(8) var new_ways: texture_2d<f32>;
@group(1) @binding(9) var old_color: texture_2d<f32>;
@group(1) @binding(10) var old_ways: texture_2d<f32>;
@group(1) @binding(11) var color_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(12) var ways_out: texture_storage_2d<rgba16float, write>;
// For each cell: how many frames its pixels have been put together from, how much cloud there
// is, and by how much new rays have lately differed from it, in light and in what gets through.
@group(1) @binding(13) var old_state: texture_2d<f32>;
@group(1) @binding(14) var state_out: texture_storage_2d<rgba16float, write>;

// Kilometres. Further than any cloud.
const NOTHING = 900.0;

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
    // Where this cell was on the last picture, how many rays its pixels have had since then,
    // and whether there was any cloud.
    let middle = (vec2f(id.xy) + 0.5) * f32(clouds.cell) / vec2f(size);
    // A ray that finds nothing tells no distance. What may be left there is a cloud that was
    // there before.
    var far = ways.y;
    if fresh.a > 0.98 && clouds.is_kept != 0u {
        far = min(far, textureLoad(old_ways, ray, 0).y);
    }
    let cell_before = place_before(middle, far);
    var had = vec4f(0.0);
    if clouds.is_kept != 0u && all(cell_before > vec2f(0.0)) && all(cell_before < vec2f(1.0)) {
        had = textureLoad(old_state, vec2i(cell_before * vec2f(rays)), 0);
        had.y = textureSampleLevel(old_state, smooth_sampler, cell_before, 0.0).y;
    }
    // One frame without a hit does not mean that a thin cloud is gone, unless one flies past it.
    let is_empty = hidden < 1e-4 && (had.y < 1e-3 || clouds.travels > 0.5);
    // What is left of a cloud stays as far away as it was. Without that, it would shine through
    // a thing that comes in front of it.
    var places = ways;
    if ways.x >= NOTHING && !is_empty && had.x > 0.0 {
        let left = textureLoad(old_ways, vec2i(cell_before * vec2f(rays)), 0);
        places = vec4f(left.xyz, ways.w);
    }
    textureStore(ways_out, ray, places);
    // By how many pixels a near cloud has moved over one behind it. At such an edge no place on
    // the last picture is right for both, so the new rays count for more there.
    var nearest = 0.0;
    var furthest = 1e9;
    for (var i = 0; i < 9; i++) {
        if fits[i] * (1.0 - colors[i].a) > 0.05 {
            nearest = max(nearest, nears[i]);
            furthest = min(furthest, nears[i]);
        }
    }
    let slip = length(clouds.moved) * 0.001 * max(nearest - furthest, 0.0) / clouds.pixel;

    let cell = clouds.cell;
    let turn = f32(cell * cell);
    // By how many pixels things move here, apart from what the wind does.
    let moves = max(clouds.travels, saturate(length((cell_before - middle) * vec2f(size)) * 2.0 - 0.2));
    // What is still becomes the average of many rays, and so it comes to rest.
    let most = turn * mix(clouds.patience, 2.5, moves);
    // One ray that differs is noise. When all of them do, and in the same way, what is kept is
    // out of date.
    let differs = max(abs(had.z), abs(had.w));
    let is_old = smoothstep(mix(0.9, 0.35, moves), mix(1.5, 0.8, moves), differs);
    let known = min(had.x, most) * (1.0 - 0.6 * is_old);
    // How much all frames of a turn say about a pixel, on average.
    var usual = 0.0;
    for (var i = 0u; i < cell * cell; i++) {
        let d = vec2f(vec2u(i % cell, i / cell)) - vec2f(clouds.offset);
        usual += exp(-1.5 * dot(d, d));
    }
    usual /= turn;
    var is_whole = true;
    var gap = vec2f(0.0);
    var most_hidden = 0.0;
    // What the rays say, first for each row of pixels and column of rays.
    var sums: array<vec4f, 3>;
    var all_squares: array<vec4f, 3>;
    // Their share, how near clouds are, and how much of them there is.
    var others: array<vec3f, 3>;
    for (var i = 0u; i < cell * cell; i++) {
        let corner = vec2u(i % cell, i / cell);
        if corner.x == 0u && !is_empty {
            let y = shares((f32(corner.y) + 0.5) / f32(cell));
            for (var j = 0; j < 3; j++) {
                sums[j] = vec4f(0.0);
                all_squares[j] = vec4f(0.0);
                others[j] = vec3f(0.0);
                for (var k = 0; k < 3; k++) {
                    let at = j + k * 3;
                    let share = y[k] * fits[at];
                    let part = colors[at] * share;
                    let there = share * (1.0 - colors[at].a);
                    sums[j] += part;
                    all_squares[j] += part * colors[at];
                    others[j] += vec3f(share, nears[at] * there, there);
                }
            }
        }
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
        let x = shares((f32(corner.x) + 0.5) / f32(cell));
        let other = others[0] * x.x + others[1] * x.y + others[2] * x.z;
        let mean = (sums[0] * x.x + sums[1] * x.y + sums[2] * x.z) / other.x;
        let squares = (all_squares[0] * x.x + all_squares[1] * x.y + all_squares[2] * x.z) / other.x;
        let spread = sqrt(max(squares - mean * mean, vec4f(0.0))) * 2.0 + 0.004 * mean;
        let away = select(other.z / max(other.y, 1e-9), far, other.z < 1e-5);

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
            // The wind moves things by a small part of a pixel in each frame. Hundreds of sharp
            // filters in a row would make a pattern out of noise there.
            var kept = vec4f(0.0);
            if moves < 1.0 {
                kept = textureSampleLevel(old_color, smooth_sampler, last, 0.0);
            }
            if moves > 0.0 {
                kept = mix(kept, sharp(last, vec2f(size)), moves);
            }
            // What new rays do not allow is only cut where something moves. All of them may
            // have missed a thin cloud.
            let cut = max(max(moves * 0.3, is_old), saturate(slip * 8.0));
            let off = (mean - kept) / (spread + 0.02 + 0.05 * kept);
            gap += clamp(vec2f(off.g, off.a), vec2f(-2.0), vec2f(2.0));
            let old = mix(kept, clamp(kept, mean - spread, mean + spread), cut);
            let is_own = all(corner == clouds.offset);
            let says = exp(-1.5 * dot(from_ray, from_ray)) ;
            let part = says / (known * usual + says);
            color = mix(old, select(color, fresh, is_own), max(part, 0.25 * saturate(slip * 2.0)));
        } else {
            is_whole = false;
        }
        most_hidden = max(most_hidden, 1.0 - color.a);
        textureStore(color_out, pixel, color);
    }
    textureStore(state_out, ray, vec4f(select(1.0, known + 1.0, is_whole), most_hidden, mix(had.zw, gap / turn, 0.12)));
}

// How much three rays in a row say about a place in the cell of the middle one.
fn shares(f: f32) -> vec3f {
    return vec3f(0.5 * (1.0 - f) * (1.0 - f), 0.5 + f - f * f, 0.5 * f * f);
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

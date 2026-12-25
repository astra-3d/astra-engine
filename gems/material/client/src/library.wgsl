//# divide
// 1 divided by each part, and 0 for 0.
fn over1(a: f32) -> f32 { return select(1.0 / a, 0.0, a == 0.0); }
fn over2(a: vec2f) -> vec2f { return select(1.0 / a, vec2f(), a == vec2f()); }
fn over3(a: vec3f) -> vec3f { return select(1.0 / a, vec3f(), a == vec3f()); }
fn over4(a: vec4f) -> vec4f { return select(1.0 / a, vec4f(), a == vec4f()); }
//# direction
// The direction with a length of 1, or 0 without one.
fn direction(a: vec3f) -> vec3f { return a * inverseSqrt(max(dot(a, a), 1e-30)); }
//# turned
fn turned_round(a: vec3f, axis: vec3f, rounds: f32) -> vec3f {
    let along = direction(axis);
    let angle = rounds * 6.2831853;
    return a * cos(angle) + cross(along, a) * sin(angle) + along * (dot(along, a) * (1.0 - cos(angle)));
}
//# blends
fn overlaid(below: vec3f, above: vec3f) -> vec3f {
    let a = saturate(below);
    let b = saturate(above);
    return select(1.0 - 2.0 * (1.0 - a) * (1.0 - b), 2.0 * a * b, a < vec3f(0.5));
}
fn softly(below: vec3f, above: vec3f) -> vec3f {
    let a = saturate(below);
    let b = saturate(above);
    return (1.0 - 2.0 * b) * a * a + 2.0 * b * a;
}
//# ramp
fn ramp(part: f32, first: vec3f, second: vec3f, third: vec3f, fourth: vec3f, second_at: f32, third_at: f32) -> vec3f {
    let a = clamp(second_at, 0.001, 0.998);
    let b = clamp(third_at, a + 0.001, 0.999);
    var out = mix(first, second, saturate(part / a));
    out = mix(out, third, saturate((part - a) / (b - a)));
    return mix(out, fourth, saturate((part - b) / (1.0 - b)));
}
//# polar
// How far, and the part of a round.
fn polar(way: vec2f) -> vec2f {
    let far = length(way);
    if far < 1e-9 { return vec2f(); }
    return vec2f(far, fract(atan2(way.y, way.x) / 6.2831853));
}
//# grain
// Between 0 and 1, and different for neighbours ("interleaved gradient noise" by Jorge Jimenez, 2014).
fn pixel_noise(at: Pixel) -> f32 {
    return fract(52.9829189 * fract(dot(floor(pixel_of(at)), vec2f(0.06711056, 0.00583715))));
}
//# checkers
// How much of a pixel is in every second stripe, exactly.
fn stripes(a: f32, wide: f32) -> f32 {
    let w = max(wide, 1e-5);
    let sum = abs(fract((a + 0.5 * w) * 0.5) - 0.5) - abs(fract((a - 0.5 * w) * 0.5) - 0.5);
    return sum * 2.0 / w;
}
fn checkers(uv: vec2f, smooth_uv: vec2f) -> f32 {
    let wide = max(abs(dpdx(smooth_uv)), abs(dpdy(smooth_uv)));
    return 0.5 - 0.5 * stripes(uv.x, wide.x) * stripes(uv.y, wide.y);
}
//# noise
// Mixes the bits of three whole numbers into three others (PCG by Mark Jarzynski and Marc Olano,
// "Hash Functions for GPU Rendering", 2020).
fn mixed(whole: vec3i) -> vec3f {
    var v = bitcast<vec3u>(whole) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 16777216.0;
}
// Soft spots of size 1, from 0 to 1.
fn spots(p: vec3f) -> f32 {
    let whole = floor(p);
    let part = p - whole;
    let soft = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    let c = vec3i(whole);
    let low = mix(
        mix(mixed(c).x, mixed(c + vec3i(1, 0, 0)).x, soft.x),
        mix(mixed(c + vec3i(0, 1, 0)).x, mixed(c + vec3i(1, 1, 0)).x, soft.x),
        soft.y,
    );
    let high = mix(
        mix(mixed(c + vec3i(0, 0, 1)).x, mixed(c + vec3i(1, 0, 1)).x, soft.x),
        mix(mixed(c + vec3i(0, 1, 1)).x, mixed(c + vec3i(1, 1, 1)).x, soft.x),
        soft.y,
    );
    return mix(low, high, soft.z);
}
// Layers, each twice as fine and half as strong. Those finer than a pixel fade to their mean, so
// that nothing shimmers far away.
fn noise(p: vec3f, layers: f32) -> f32 {
    return noise_at(p, layers, max(length(dpdx(p)), length(dpdy(p))));
}
// The same for corners, which have no size.
fn noise_still(p: vec3f, layers: f32) -> f32 { return noise_at(p, layers, 0.0); }
fn noise_at(p: vec3f, layers: f32, pixel: f32) -> f32 {
    var sum = 0.0;
    var all = 0.0;
    var strength = 1.0;
    var size = 1.0;
    for (var i = 0; i < 8; i++) {
        let share = clamp(layers - f32(i), 0.0, 1.0) * strength;
        if share <= 0.0 {
            break;
        }
        let seen = 1.0 - smoothstep(0.25, 0.75, pixel * size);
        // Turned and moved, so that the layers do not lie on the same grid.
        let q = vec3f(p.x * 0.8 - p.z * 0.6, p.y, p.x * 0.6 + p.z * 0.8) * size + f32(i) * 17.3;
        if seen > 0.0 {
            sum += share * mix(0.5, spots(q), seen);
        } else {
            sum += share * 0.5;
        }
        all += share;
        strength *= 0.5;
        size *= 2.0;
    }
    return select(sum / all, 0.5, all == 0.0);
}
//# cells
// How far the middle of the nearest cell is, how far the edge to the next one, and the number of
// the cell from 0 to 1.
fn stones(p: vec3f) -> vec3f {
    let whole = floor(p);
    let part = p - whole;
    var first = 8.0;
    var second = 8.0;
    var own = 0.0;
    for (var i = 0; i < 27; i++) {
        let next = vec3i(i % 3, i / 3 % 3, i / 9) - 1;
        let dice = mixed(vec3i(whole) + next);
        let way = vec3f(next) + dice - part;
        let far = dot(way, way);
        if far < first {
            second = first;
            first = far;
            own = fract(dice.x * 7.31 + dice.y);
        } else if far < second {
            second = far;
        }
    }
    let middle = sqrt(first);
    return vec3f(middle, (sqrt(second) - middle) * 0.5, own);
}
//# bumps
// Bends a normal by a colour of a texture of normals. `smooth_uv` are its coordinates without jumps.
fn bent(at: Pixel, normal: vec3f, color: vec3f, smooth_uv: vec2f, strength: f32) -> vec3f {
    let way = normal_in(color.rg, strength);
    return turned(normal, dpdx(at.near), dpdy(at.near), dpdx(smooth_uv), dpdy(smooth_uv), way);
}
fn bent_by(at: Pixel, normal: vec3f, texture: u32, uv: vec2f, smooth_uv: vec2f, strength: f32) -> vec3f {
    let color = look_up_at(texture, uv, dpdx(smooth_uv), dpdy(smooth_uv)).rgb;
    let out = bent(at, normal, color, smooth_uv, strength);
    // The white texture stands for none.
    return select(out, normal, texture == 0u);
}
//# heights
// Bends a normal as if the surface were so many metres higher: against the way in which the height
// grows, which follows from how it changes from pixel to pixel.
fn raised(at: Pixel, normal: vec3f, height: f32) -> vec3f {
    let near_x = dpdxFine(at.near);
    let near_y = dpdyFine(at.near);
    let a = cross(near_y, normal);
    let b = cross(normal, near_x);
    let area = dot(near_x, a);
    let grows = a * dpdxFine(height) + b * dpdyFine(height);
    let out = normal * abs(area) - grows * sign(area);
    let long = dot(out, out);
    return select(normal, out * inverseSqrt(max(long, 1e-36)), long > 1e-36);
}
//# parallax
// Follows the look into a surface whose red says how high it is, from 0 to 1 at the top. Returns the
// coordinates where it ends, and how deep that is from 0 to 1.
fn sunk(at: Pixel, texture: u32, uv: vec2f, smooth_uv: vec2f, depth: f32, most: f32) -> vec3f {
    let near_x = dpdx(at.near);
    let near_y = dpdy(at.near);
    let across = dpdx(smooth_uv);
    let down = dpdy(smooth_uv);
    let a = cross(near_y, at.normal);
    let b = cross(at.normal, near_x);
    let area = dot(near_x, a);
    if texture == 0u || depth <= 0.0 || abs(area) < 1e-20 {
        return vec3f(uv, 0.0);
    }
    // How the coordinates change on the way from the top to the bottom.
    let facing = max(dot(at.eye, at.normal), 0.15);
    let side = (at.normal * dot(at.eye, at.normal) - at.eye) * (depth / facing / area);
    let x = dot(a, side);
    let y = dot(b, side);
    let way = across * x + down * y;
    // More steps than pixels on the way would show nothing more.
    let steps = clamp(ceil(length(vec2f(x, y))), 1.0, clamp(most, 1.0, 64.0));
    var before = 1.0 - look_up_at(texture, uv, across, down).r;
    var deep = 0.0;
    var last = 0.0;
    for (var i = 1.0; i <= steps && before > last; i += 1.0) {
        deep = i / steps;
        let here = 1.0 - look_up_at(texture, uv + way * deep, across, down).r;
        if here <= deep {
            // Between the last two, where the lines through them meet.
            let above = before - last;
            let below = deep - here;
            deep = mix(last, deep, above / max(above + below, 1e-6));
            break;
        }
        before = here;
        last = deep;
    }
    return vec3f(uv + way * deep, deep);
}
//# varied
// A texture that is moved elsewhere from spot to spot, so that nobody sees it repeat.
fn varied(texture: u32, uv: vec2f, smooth_uv: vec2f, size: f32) -> vec4f {
    let across = dpdx(smooth_uv);
    let down = dpdy(smooth_uv);
    let spot = spots(vec3f(smooth_uv / max(size, 0.01), 0.5)) * 8.0;
    let whole = floor(spot);
    let one = mixed(vec3i(i32(whole), 7, 3)).xy;
    let two = mixed(vec3i(i32(whole) + 1, 7, 3)).xy;
    let a = look_up_at(texture, uv + one, across, down);
    let b = look_up_at(texture, uv + two, across, down);
    // The brighter one comes through first, so that the change follows what is in the picture.
    let more = dot(a.rgb - b.rgb, vec3f(0.3333));
    return mix(a, b, smoothstep(0.2, 0.8, spot - whole - 0.3 * more));
}
//# bricks
// How much of a pixel is on a brick, a number of the brick, and the place on it.
fn brick_wall(uv: vec2f, smooth_uv: vec2f, times: vec2f, gap: f32, shift: f32) -> vec4f {
    let row = floor(uv.y);
    let place = vec2f(uv.x + shift * (row - 2.0 * floor(row * 0.5)), uv.y);
    let brick = floor(place);
    let on = place - brick;
    let wide = max(max(abs(dpdx(smooth_uv)), abs(dpdy(smooth_uv))), vec2f(1e-5));
    // As wide on all sides, however long the bricks are.
    let half = 0.5 * clamp(gap, 0.0, 1.0) * vec2f(min(times.x / max(times.y, 1e-5), 1.0), min(times.y / max(times.x, 1e-5), 1.0));
    let edge = min(on, 1.0 - on);
    let sharp = saturate((edge - half) / wide + 0.5);
    // Far away it is as bright as bricks and gaps together.
    let all = 1.0 - 2.0 * half;
    let seen = mix(sharp, all, smoothstep(vec2f(0.3), vec2f(1.0), wide));
    return vec4f(seen.x * seen.y, mixed(vec3i(vec2i(brick), 11)).x, on);
}
//# scatter
// A picture many times, each somewhere else, turned and of another size. Those with a higher number
// lie on top. Returns the colour and how much of it covers what is below.
struct Scattered { color: vec4f, own: f32 }
fn scattered(texture: u32, uv: vec2f, smooth_uv: vec2f, chance: f32, size: f32, vary: f32, turn: f32) -> Scattered {
    let across = dpdx(smooth_uv);
    let down = dpdy(smooth_uv);
    let whole = vec2i(floor(uv));
    var out = Scattered(vec4f(), 0.0);
    var tops: array<f32, 9>;
    var texels: array<vec4f, 9>;
    var count = 0;
    for (var i = 0; i < 9; i++) {
        let cell = whole + vec2i(i % 3, i / 3) - 1;
        let place = mixed(vec3i(cell, 11));
        let other = mixed(vec3i(cell, 12));
        if place.z >= chance {
            continue;
        }
        let long = clamp(size * (1.0 - clamp(vary, 0.0, 1.0) * other.x), 0.01, 1.4);
        let angle = (other.y - 0.5) * 6.2831853 * turn;
        let c = cos(angle) / long;
        let s = sin(angle) / long;
        let round = mat2x2f(c, -s, s, c);
        let on = round * (uv - vec2f(cell) - place.xy) + 0.5;
        if any(on < vec2f()) || any(on > vec2f(1.0)) {
            continue;
        }
        let texel = look_up_at(texture, on, round * across, round * down);
        if texel.a <= 0.0 {
            continue;
        }
        // Sorted from the lowest to the highest.
        var at = count;
        while at > 0 {
            if tops[at - 1] <= other.z {
                break;
            }
            tops[at] = tops[at - 1];
            texels[at] = texels[at - 1];
            at--;
        }
        tops[at] = other.z;
        texels[at] = texel;
        count++;
    }
    for (var i = 0; i < count; i++) {
        let texel = texels[i];
        let alpha = texel.a + out.color.a * (1.0 - texel.a);
        let color = mix(out.color.rgb * out.color.a, texel.rgb, texel.a) / alpha;
        out.color = vec4f(color, alpha);
        out.own = select(out.own, tops[i], texel.a >= 0.5);
    }
    return out;
}
//# sides
// A texture that is laid on from three sides, for things without coordinates.
fn three_sides(texture: u32, p: vec3f, normal: vec3f, sharp: f32) -> vec4f {
    let across = dpdx(p);
    let down = dpdy(p);
    var share = pow(abs(normal) + 1e-4, vec3f(max(sharp, 0.5)));
    // What is hardly seen is not looked up.
    share = max(share / (share.x + share.y + share.z) - 0.02, vec3f());
    share /= share.x + share.y + share.z;
    var out = vec4f();
    if share.x > 0.0 {
        out += share.x * look_up_at(texture, vec2f(p.z, -p.y), across.zy * vec2f(1.0, -1.0), down.zy * vec2f(1.0, -1.0));
    }
    if share.y > 0.0 {
        out += share.y * look_up_at(texture, p.xz, across.xz, down.xz);
    }
    if share.z > 0.0 {
        out += share.z * look_up_at(texture, vec2f(p.x, -p.y), across.xy * vec2f(1.0, -1.0), down.xy * vec2f(1.0, -1.0));
    }
    return out;
}
//# thing
// A number of each thing, from 0 to 1.
fn number_of(thing: u32) -> f32 { return mixed(vec3i(i32(thing), 5, 9)).x; }
//# wind
// The way that wind moves something: gusts that travel over the land, and a quick flutter.
fn wind(at: Pixel, high: f32, blows: vec3f, speed: f32, gust: f32, flutter: f32) -> vec3f {
    let long = max(length(blows), 1e-6);
    let ahead = blows / long;
    let up = max(high, 0.0);
    let travels = at.world - ahead * at.time * speed;
    // Never quite still, and never the other way.
    let strong = 0.25 + 1.5 * spots(travels / max(gust, 0.01));
    let own = number_of(at.thing) * 6.2831853;
    let quick = at.time * speed * 2.0 + own + dot(at.own, vec3f(3.1, 2.3, 3.7));
    let shakes = vec3f(sin(quick), 0.4 * sin(quick * 1.7), cos(quick * 1.3)) * flutter;
    // What bends to the side also gets lower.
    let bend = ahead * long * strong * up * up;
    let lower = vec3f(0.0, -0.5 * dot(bend, bend) / max(up, 0.05), 0.0);
    return bend + lower + shakes * min(up, 1.0);
}
//# layers
// One look over another one.
fn laid(below: Surface, above: Surface, how_much: f32) -> Surface {
    let part = saturate(how_much);
    var out: Surface;
    out.color = mix(below.color, above.color, part);
    out.roughness = mix(below.roughness, above.roughness, part);
    out.metallic = mix(below.metallic, above.metallic, part);
    let normal = mix(below.normal, above.normal, part);
    out.normal = normal * inverseSqrt(max(dot(normal, normal), 1e-30));
    out.light = mix(below.light, above.light, part);
    out.opacity = mix(below.opacity, above.opacity, part);
    out.coat = mix(below.coat, above.coat, part);
    out.coat_roughness = mix(below.coat_roughness, above.coat_roughness, part);
    out.coat_normal = mix(below.coat_normal, above.coat_normal, part);
    out.fuzz = mix(below.fuzz, above.fuzz, part);
    out.fuzz_roughness = mix(below.fuzz_roughness, above.fuzz_roughness, part);
    out.stretch = mix(below.stretch, above.stretch, part);
    out.scratches = mix(below.scratches, above.scratches, part);
    out.inside = mix(below.inside, above.inside, part);
    out.thin = mix(below.thin, above.thin, part);
    out.through = mix(below.through, above.through, part);
    out.bend = mix(below.bend, above.bend, part);
    out.thick = mix(below.thick, above.thick, part);
    out.blur = mix(below.blur, above.blur, part);
    return out;
}
// Nothing at 0 and everything at 1, whatever the heights are. In between, it is there where it
// stands out above the other.
fn by_height(part: f32, below: f32, above: f32, soft: f32) -> f32 {
    let edge = max(soft, 0.0001);
    let lift = (saturate(part) * 2.0 - 1.0) * (1.0 + edge);
    return saturate((saturate(above) - saturate(below) + lift) / edge * 0.5 + 0.5);
}
//# shown
fn shown1(a: f32) -> vec3f { return vec3f(a); }
fn shown2(a: vec2f) -> vec3f { return vec3f(a, 0.0); }
fn shown3(a: vec3f) -> vec3f { return a; }
fn shown4(a: vec4f) -> vec3f { return a.rgb; }
//# paint
// The cell of a block of paint, or nothing where there is no block. `paint.rs` has the order.
fn paint_cell(coat: u32, low: vec3i, count: vec3i, cell: vec3i) -> vec4f {
    let block = (cell >> vec3u(2u)) - low;
    if any(block < vec3i()) || any(block >= count) { return vec4f(); }
    let place = own_texture(coat, 8u + u32(block.x + count.x * (block.y + count.y * block.z)));
    if place == 0u { return vec4f(); }
    let own = vec3u(cell & vec3i(3));
    return unpack4x8unorm(own_texture(coat, place + own.x + 4u * own.y + 16u * own.z));
}
// The four kinds of paint at a place on the thing.
fn painted(at: Pixel, coat: u32) -> vec4f {
    if coat == 0u { return vec4f(); }
    let size = own_number(coat, 0u);
    let low = vec3i(vec3u(own_texture(coat, 1u), own_texture(coat, 2u), own_texture(coat, 3u)));
    let count = vec3i(vec3u(own_texture(coat, 4u), own_texture(coat, 5u), own_texture(coat, 6u)));
    let place = at.own / size - 0.5;
    let first = floor(place);
    let part = place - first;
    let cell = vec3i(first);
    var sum = vec4f();
    for (var i = 0; i < 8; i++) {
        let corner = vec3i(i & 1, (i >> 1u) & 1, i >> 2u);
        let share = mix(1.0 - part, part, vec3f(corner));
        sum += paint_cell(coat, low, count, cell + corner) * (share.x * share.y * share.z);
    }
    return sum;
}

//# divide
// 1 divided by each part, and 0 for 0.
fn over1(a: f32) -> f32 { return select(1.0 / a, 0.0, a == 0.0); }
fn over2(a: vec2f) -> vec2f { return select(1.0 / a, vec2f(), a == vec2f()); }
fn over3(a: vec3f) -> vec3f { return select(1.0 / a, vec3f(), a == vec3f()); }
fn over4(a: vec4f) -> vec4f { return select(1.0 / a, vec4f(), a == vec4f()); }
//# direction
// The direction with a length of 1, or 0 without one.
fn direction(a: vec3f) -> vec3f { return a * inverseSqrt(max(dot(a, a), 1e-30)); }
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
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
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

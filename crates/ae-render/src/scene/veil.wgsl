// How much light still gets through see-through surfaces, whatever order they are drawn in.
//
// For each pixel it is known how near the nearest such surface is and how far the farthest. The way
// between them, from 0 to VEIL_LAST, is cut into parts, and at the end of each is written how much
// of the light is lost up to there, as a sum of logarithms. Sums do not depend on an order. A
// surface at some place reads the sum there, without its own part. That is exact for two surfaces,
// and for more of them if they are two parts from each other.

const VEIL_PART: f32 = 0.25;
const VEIL_LAST: f32 = 0.75;
// Small numbers far away would lose their digits in 16 bits.
const VEIL_SCALE: f32 = 256.0;

// `ends` has the depth of the nearest one, and of the farthest below 0. Depth is 0 at infinity.
fn veil_place(ends: vec2f, depth: f32) -> f32 {
    let nearest = ends.x / VEIL_SCALE;
    let long = nearest + ends.y / VEIL_SCALE;
    if long <= nearest * 2e-3 {
        // They all lie on each other. Something else can still be behind them.
        return select(0.0, 1.0, depth < nearest * 0.996);
    }
    return (nearest - depth) / long * VEIL_LAST;
}

// What a surface at `at` adds to the sums, for each unit of what it takes away.
fn veil_share(at: f32) -> vec4f {
    return saturate((vec4f(0.25, 0.5, 0.75, 1.0) - at) / VEIL_PART);
}

fn veil_sum(sums: vec4f, at: f32) -> f32 {
    if at <= 0.0 {
        return 0.0;
    }
    if at > VEIL_LAST + 0.001 {
        // Behind all of them.
        return sums.w;
    }
    let part = at / VEIL_PART;
    let all = array(0.0, sums.x, sums.y, sums.z, sums.w);
    let i = min(u32(part), 3u);
    return mix(all[i], all[i + 1u], part - f32(i));
}

// The colours that some of them let through together, if they take away `before` of the sum `whole`.
// All of them let `through` through. It is exact for the first and the last of these sums.
fn veil_tint(through: vec3f, before: f32, whole: f32) -> vec3f {
    if before <= 0.0 || whole <= 1e-4 {
        return vec3f(1.0);
    }
    return pow(clamp(through, vec3f(1e-3), vec3f(1.0)), vec3f(min(before / whole, 1.0)));
}

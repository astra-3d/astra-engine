// The water of `wash.wgsl` as points and pixels see it. Needs `layout.wgsl`.

// As in `wash.rs`.
const WASH_SIZE = 128.0;
const WASH_CELLS = 512.0;

// How much of the water at a place is that of the simulation, for a place relative to the camera.
// The rest is the formula of `surf.wgsl`, which the simulation follows at its border.
fn wash_part(rest: vec2f) -> f32 {
    if water.wash <= 0.0 {
        return 0.0;
    }
    let inside = min(rest - water.wash_low, water.wash_low + WASH_SIZE - rest);
    return water.wash * smoothstep(3.0, 11.0, min(inside.x, inside.y));
}

// Whether `wash_part` is 1 at a point and at those next to it, which are at most 2 m away here.
fn is_all_wash(rest: vec2f) -> bool {
    let inside = min(rest - water.wash_low, water.wash_low + WASH_SIZE - rest);
    return min(inside.x, inside.y) > 14.0;
}

// A smooth curve through 16 texels, as the ones between only four show the cells.
fn wash_smooth(picture: texture_2d<f32>, picture_sampler: sampler, place: vec2f) -> vec4f {
    let at = place * (WASH_CELLS / WASH_SIZE) - 0.5;
    let corner = floor(at);
    let f = at - corner;
    let g = 1.0 - f;
    let w0 = g * g * g / 6.0;
    let w1 = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
    let w3 = f * f * f / 6.0;
    let low = w0 + w1;
    let high = 1.0 - low;
    let first = (corner - 0.5 + w1 / low) / WASH_CELLS;
    let last = (corner + 1.5 + w3 / high) / WASH_CELLS;
    return low.y * (low.x * textureSampleLevel(picture, picture_sampler, first, 0.0)
        + high.x * textureSampleLevel(picture, picture_sampler, vec2f(last.x, first.y), 0.0))
        + high.y * (low.x * textureSampleLevel(picture, picture_sampler, vec2f(first.x, last.y), 0.0)
        + high.x * textureSampleLevel(picture, picture_sampler, last, 0.0));
}

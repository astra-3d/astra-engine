// The water of `wash.wgsl` as points and pixels see it. Needs `layout.wgsl`.

// As in `wash.rs`: a small square with small cells, and one around it with cells that are four times
// as large. They are the layers of each picture.
const WASH_CELLS = 512.0;
const WASH_SIZE = 128.0;
const WASH_WIDE = 512.0;

// How far a place is inside of a square, in metres.
fn wash_inside(rest: vec2f, low: vec2f, size: f32) -> f32 {
    let inside = min(rest - low, low + size - rest);
    return min(inside.x, inside.y);
}

// How much of the water at a place is that of the simulation, for a place relative to the camera.
// The rest is the formula of `surf.wgsl`, which the simulation follows at its border.
fn wash_part(rest: vec2f) -> f32 {
    if water.wash_wide <= 0.0 {
        return 0.0;
    }
    return water.wash_wide * smoothstep(12.0, 90.0, wash_inside(rest, water.wash_wide_low, WASH_WIDE));
}

// How much of that is the small square.
fn wash_fine(rest: vec2f) -> f32 {
    if water.wash <= 0.0 {
        return 0.0;
    }
    return water.wash * smoothstep(4.0, 16.0, wash_inside(rest, water.wash_low, WASH_SIZE));
}

// Whether `wash_part` is 1 at a point and at those next to it.
fn is_all_wash(rest: vec2f) -> bool {
    return water.wash_wide >= 1.0 && wash_inside(rest, water.wash_wide_low, WASH_WIDE) > 100.0;
}

// A smooth curve through 16 texels, as the ones between only four show the cells.
fn wash_smooth(picture: texture_2d_array<f32>, picture_sampler: sampler, place: vec2f, size: f32, layer: i32) -> vec4f {
    let at = place * (WASH_CELLS / size) - 0.5;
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
    return low.y * (low.x * textureSampleLevel(picture, picture_sampler, first, layer, 0.0)
        + high.x * textureSampleLevel(picture, picture_sampler, vec2f(last.x, first.y), layer, 0.0))
        + high.y * (low.x * textureSampleLevel(picture, picture_sampler, vec2f(first.x, last.y), layer, 0.0)
        + high.x * textureSampleLevel(picture, picture_sampler, last, layer, 0.0));
}

// Which squares to read, for `fine` from `wash_fine`: the first and the last layer. Mostly it is one.
// A loop over them costs far less than one branch for each, even where only one is taken.
fn wash_layers(fine: f32) -> vec2i {
    return vec2i(select(0, 1, fine <= 0.0), select(1, 0, fine >= 1.0));
}

// How much of the water is that of a layer, and how wide its square is.
fn wash_layer(layer: i32, fine: f32) -> vec2f {
    return select(vec2f(1.0 - fine, WASH_WIDE), vec2f(fine, WASH_SIZE), layer == 0);
}

// The same from both squares, for a place in the sector of the camera.
fn wash_at(picture: texture_2d_array<f32>, picture_sampler: sampler, place: vec2f, fine: f32) -> vec4f {
    var found = vec4f(0.0);
    let layers = wash_layers(fine);
    for (var layer = layers.x; layer <= layers.y; layer++) {
        let part = wash_layer(layer, fine);
        found += part.x * wash_smooth(picture, picture_sampler, place, part.y, layer);
    }
    return found;
}

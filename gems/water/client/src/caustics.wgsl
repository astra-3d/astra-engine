// Where waves gather the light of the sun below the water.
//
// A net of water is moved as light moves on its way down. Where its meshes get smaller, light
// gets brighter by as much. The four colours are four depths. `layers.wgsl` reads them.

const WIDE = 32.0;
// Beyond the edges, for light that comes in from there.
const EDGE = 5.0;
// Quads along a side of the net, and texels along a side of the picture.
override NET = 224u;
override SIZE = 512.0;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) rest: vec2f,
    @location(1) @interpolate(flat) layer: u32,
}

@group(0) @binding(0) var slopes: texture_2d<f32>;
@group(0) @binding(1) var slope_sampler: sampler;
@group(0) @binding(2) var<uniform> wind: vec4f;

// A smooth curve through 16 texels. With only four, light would show the grid of the slopes:
// how much it gathers comes from how slopes change.
fn slope_at(at: vec2f) -> vec2f {
    let size = vec2f(textureDimensions(slopes));
    let place = at * size - 0.5;
    let corner = floor(place);
    let f = place - corner;
    let g = 1.0 - f;
    let w0 = g * g * g / 6.0;
    let w1 = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
    let w3 = f * f * f / 6.0;
    let low = w0 + w1;
    let high = 1.0 - low;
    let first = (corner - 0.5 + w1 / low) / size;
    let last = (corner + 1.5 + w3 / high) / size;
    return low.y * (low.x * textureSampleLevel(slopes, slope_sampler, first, 0.0).xy
        + high.x * textureSampleLevel(slopes, slope_sampler, vec2f(last.x, first.y), 0.0).xy)
        + high.y * (low.x * textureSampleLevel(slopes, slope_sampler, vec2f(first.x, last.y), 0.0).xy
        + high.x * textureSampleLevel(slopes, slope_sampler, last, 0.0).xy);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) layer: u32) -> Out {
    let point = vec2u(index % (NET + 1u), index / (NET + 1u));
    let rest = vec2f(point) / f32(NET) * (WIDE + 2.0 * EDGE) - EDGE;
    let slope = slope_at(rest / WIDE);
    var depths = array(1.0, 2.5, 6.0, 15.0);
    // Water bends light by a quarter of the slope, towards where the water is higher.
    let turned = wind.xy * slope.x + vec2f(-wind.y, wind.x) * slope.y;
    let moved = rest - turned * 0.25 * depths[layer];
    var out: Out;
    let at = moved / WIDE * 2.0 - 1.0;
    out.position = vec4f(at.x, -at.y, 0.5, 1.0);
    out.rest = rest;
    out.layer = layer;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let across = dpdx(in.rest);
    let down = dpdy(in.rest);
    let texel = WIDE / SIZE;
    let gathered = min(abs(across.x * down.y - across.y * down.x) / (texel * texel), 16.0);
    return select(vec4f(0.0), vec4f(gathered), vec4u(0u, 1u, 2u, 3u) == vec4u(in.layer));
}

@vertex
fn everywhere(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.5, 1.0);
}

@fragment
fn nothing() -> @location(0) vec4f {
    return vec4f(0.0);
}

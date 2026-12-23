// Where waves gather the light of the sun below the water.
//
// A net of water is moved as light moves on its way down. Where its meshes get smaller, light
// gets brighter by as much. Red, green and blue are three depths. `through.wgsl` reads it.

const WIDE = 32.0;
// Beyond the edges, for light that comes in from there.
const EDGE = 4.0;
const NET = 224u;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) rest: vec2f,
    @location(1) @interpolate(flat) layer: u32,
}

@group(0) @binding(0) var slopes: texture_2d<f32>;
@group(0) @binding(1) var slope_sampler: sampler;
@group(0) @binding(2) var<uniform> wind: vec4f;

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) layer: u32) -> Out {
    let quad = index / 6u;
    var corners = array(vec2u(0, 0), vec2u(1, 0), vec2u(0, 1), vec2u(0, 1), vec2u(1, 0), vec2u(1, 1));
    let point = vec2u(quad % NET, quad / NET) + corners[index % 6u];
    let rest = vec2f(point) / f32(NET) * (WIDE + 2.0 * EDGE) - EDGE;
    let slope = textureSampleLevel(slopes, slope_sampler, rest / WIDE, 0.6).xy;
    var depths = array(1.0, 4.0, 12.0);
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
    let texel = WIDE / 512.0;
    let gathered = min(abs(across.x * down.y - across.y * down.x) / (texel * texel), 12.0);
    return vec4f(select(vec3f(0.0), vec3f(gathered), vec3u(0u, 1u, 2u) == vec3u(in.layer)), 0.0);
}

@vertex
fn everywhere(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.5, 1.0);
}

@fragment
fn nothing() -> @location(0) vec4f {
    return vec4f(0.0);
}

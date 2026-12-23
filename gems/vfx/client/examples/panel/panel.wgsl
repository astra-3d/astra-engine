// A tile is one five by seven letter or a solid bar.
struct Letter {
    @builtin(position) at: vec4f,
    @location(0) cell: vec2f,
    @location(1) @interpolate(flat) ink: vec4f,
    @location(2) @interpolate(flat) mask: vec2u,
}

@vertex
fn vertex(@builtin(vertex_index) id: u32, @location(0) rect: vec4f, @location(1) ink: vec4f,
          @location(2) mask: vec2u) -> Letter {
    let i = array(0u, 1u, 2u, 2u, 1u, 3u)[id];
    let uv = vec2f(f32(i & 1u), f32(i >> 1u));
    return Letter(vec4f(rect.xy + rect.zw * uv, 0., 1.), uv * vec2f(5., 7.), ink, mask);
}

@fragment
fn fragment(letter: Letter) -> @location(0) vec4f {
    let p = min(vec2u(letter.cell), vec2u(4u, 6u));
    let bits = select(letter.mask.x, letter.mask.y, p.x == 4u);
    let bit = (p.x & 3u) * 8u + p.y;
    if ((bits >> bit) & 1u) == 0u { discard; }
    return letter.ink;
}

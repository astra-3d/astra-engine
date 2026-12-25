// Colours of the pictures that tell how something is drawn.

// Colours that are easy to tell apart.
fn color_of(number: u32) -> vec3f {
    var n = number * 747796405u + 2891336453u;
    n = ((n >> ((n >> 28u) + 4u)) ^ n) * 277803737u;
    n = (n >> 22u) ^ n;
    let hue = f32(n & 0xffffu) / 65536.0 * 6.0;
    let light = 0.55 + 0.45 * f32(n >> 24u) / 255.0;
    let color = clamp(abs((vec3f(hue, hue + 4.0, hue + 2.0) % 6.0) - 3.0) - 1.0, vec3f(), vec3f(1.0));
    return mix(vec3f(1.0), color, 0.75) * light;
}

// From red for the finest to blue for the coarsest. `error` is a part of the size of the mesh.
fn detail_color(error: f32) -> vec3f {
    let part = clamp((log2(max(error, 1e-6)) + 15.0) / 12.0, 0.0, 1.0);
    return clamp(
        1.5 - abs(4.0 * part - vec3f(0.5, 1.75, 3.25)) * vec3f(0.9),
        vec3f(0.08),
        vec3f(1.0),
    );
}

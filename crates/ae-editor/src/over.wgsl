// What the editor draws over the scene: the grid of the floor, and an edge around what is
// selected.

struct Eye {
    // With the distance at which depth is 1.
    position: vec4f,
    // As far as the edge of the picture at a distance of 1.
    right: vec4f,
    up: vec4f,
    // With the distance to what is looked at.
    forward: vec4f,
    // Linear. The last number turns the grid on.
    grid: vec4f,
    edge: vec4f,
    axis_x: vec4f,
    axis_z: vec4f,
}
@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var chosen: texture_2d<f32>;

struct Pixel {
    @builtin(position) at: vec4f,
    @location(0) ray: vec3f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Pixel {
    // One triangle that covers the picture.
    let at = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    let ray = eye.forward.xyz + eye.right.xyz * at.x + eye.up.xyz * at.y;
    return Pixel(vec4f(at, 0.0, 1.0), ray);
}

// How much of a pixel lines cover that are a cell apart.
fn lines(p: vec2f, pixel: vec2f, cell: f32) -> f32 {
    let away = abs(fract(p / cell + 0.5) - 0.5) * cell / pixel;
    let hit = clamp(1.0 - away, vec2f(0.0), vec2f(1.0));
    // Cells of a few pixels would flicker.
    let calm = clamp(cell / pixel / 6.0 - 0.5, vec2f(0.0), vec2f(1.0));
    return max(hit.x * calm.x, hit.y * calm.y);
}

fn over(back: vec4f, color: vec3f, cover: f32) -> vec4f {
    return vec4f(color * cover, cover) + back * (1.0 - cover);
}

@fragment
fn fragment(in: Pixel) -> @location(0) vec4f {
    var out = vec4f(0.0);
    let down = -in.ray.y * sign(eye.position.y);
    let far = abs(eye.position.y) / max(down, 1e-6);
    let p = eye.position.xz + in.ray.xz * far;
    let pixel = max(fwidth(p), vec2f(1e-6));
    let at = vec2i(in.at.xy);
    // Things in front hide it. One that lies in the floor does not.
    let scene = eye.position.w / max(textureLoad(depth, at, 0), 1e-9);
    if eye.grid.w > 0.0 && down > 1e-6 && far * 0.998 < scene {
        // Ten times larger cells take over as the eye goes away, without a jump.
        let steps = log2(eye.forward.w) / log2(10.0);
        let cell = pow(10.0, floor(steps) - 1.0);
        let fine = lines(p, pixel, cell) * (1.0 - fract(steps));
        let grid = max(max(fine * 0.5, lines(p, pixel, cell * 10.0) * 0.75), lines(p, pixel, cell * 100.0));
        let fade = exp(-pow(far / (eye.forward.w * 5.0), 2.0));
        out = over(out, eye.grid.rgb, grid * fade);
        let axes = clamp(1.4 - abs(p) / pixel, vec2f(0.0), vec2f(1.0)) * fade * 0.8;
        out = over(out, eye.axis_z.rgb, axes.x);
        out = over(out, eye.axis_x.rgb, axes.y);
    }
    if eye.edge.w > 0.0 {
        let size = vec2i(textureDimensions(chosen)) - 1;
        let reach = eye.edge.w;
        let wide = i32(ceil(reach));
        var near = 0.0;
        for (var y = -wide; y <= wide; y++) {
            for (var x = -wide; x <= wide; x++) {
                let there = clamp(at + vec2i(x, y), vec2i(0), size);
                let cover = clamp(reach + 0.5 - length(vec2f(f32(x), f32(y))), 0.0, 1.0);
                near = max(near, textureLoad(chosen, there, 0).r * cover);
            }
        }
        out = over(out, eye.edge.rgb, near * (1.0 - textureLoad(chosen, at, 0).r));
    }
    return out;
}

@vertex
fn chosen_vertex(
    @location(0) place: vec3f,
    @location(1) x: vec4f,
    @location(2) y: vec4f,
    @location(3) z: vec4f,
    @location(4) w: vec4f,
) -> @builtin(position) vec4f {
    return mat4x4f(x, y, z, w) * vec4f(place, 1.0);
}

@fragment
fn chosen_fragment() -> @location(0) vec4f {
    return vec4f(1.0);
}

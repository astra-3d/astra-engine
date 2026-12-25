// Light that a lens scatters: bright things have a soft glow. The picture is made smaller again
// and again, and on the way back each size is spread a little and added to the next.

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var between: sampler;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    let at = vec2f(f32(index & 1u) * 2.0, f32(index >> 1u) * 2.0);
    return Corner(vec4f(at * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), at);
}

fn look(uv: vec2f) -> vec3f {
    return max(textureSampleLevel(picture, between, uv, 0.0).rgb, vec3f());
}

// One pixel that is brighter than everything else counts less, or its glow would come and go while
// it moves from pixel to pixel.
fn calm(light: vec3f) -> vec4f {
    let c = min(light, vec3f(4096.0));
    return vec4f(c, 1.0) / (1.0 + max(c.r, max(c.g, c.b)));
}

@fragment
fn first(in: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(picture));
    var sum = vec4f();
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        sum += calm(look(in.uv + way * step));
    }
    return vec4f(sum.rgb / sum.a, 1.0);
}

// Four looks between the pixels, so each covers four by four of them, with those in the middle
// counting more.
@fragment
fn smaller(in: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(picture));
    var sum = look(in.uv) * 2.0;
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        sum += look(in.uv + way * step * 1.25);
    }
    return vec4f(sum / 6.0, 1.0);
}

// Added to the next larger one, which is worth as much.
@fragment
fn larger(in: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(picture));
    var sum = look(in.uv) * 4.0;
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        sum += look(in.uv + way * step);
        let side = select(vec2f(way.x, 0.0), vec2f(0.0, way.x), i > 1);
        sum += look(in.uv + side * step) * 2.0;
    }
    return vec4f(sum / 16.0, 1.0);
}

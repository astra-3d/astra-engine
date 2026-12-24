// Puts see-through surfaces over the solid ones, and makes smaller versions of a picture. With
// `blur.wgsl`.

@group(0) @binding(0) var solid_depth: texture_depth_2d;
@group(0) @binding(1) var solid_picture: texture_2d<f32>;
@group(0) @binding(2) var solid_sampler: sampler;
@group(0) @binding(3) var ends: texture_2d<f32>;
@group(0) @binding(4) var through: texture_2d<f32>;
@group(0) @binding(5) var bent: texture_2d<f32>;
@group(0) @binding(6) var light: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    let uv = vec2f(f32(index << 1u & 2u), f32(index & 2u));
    return Corner(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn half_size(in: Corner) -> @location(0) vec4f {
    return textureSampleLevel(solid_picture, solid_sampler, in.uv, 0.0);
}

@fragment
fn show(in: Corner) -> @location(0) vec4f {
    let pixel = vec2i(in.position.xy);
    let nearest = textureLoad(ends, pixel, 0).x / 256.0;
    if nearest <= 0.0 {
        discard;
    }
    let bend = textureLoad(bent, pixel, 0).xyz;
    var behind = textureLoad(solid_picture, pixel, 0);
    if any(bend != vec3f()) {
        var uv = in.uv + bend.xy;
        // Something in front of it is not seen through it.
        let size = vec2f(textureDimensions(solid_depth));
        let there = textureLoad(solid_depth, vec2i(clamp(uv * size, vec2f(), size - 1.0)), 0);
        uv = select(uv, in.uv, there > nearest);
        behind = blurred(solid_picture, solid_sampler, uv, bend.z);
    }
    let left = textureLoad(through, pixel, 0).rgb;
    let own = textureLoad(light, pixel, 0).rgb;
    let covers = 1.0 - dot(left, vec3f(0.3333));
    return vec4f(behind.rgb * left + own, max(behind.a, max(covers, saturate(max(own.r, max(own.g, own.b))))));
}

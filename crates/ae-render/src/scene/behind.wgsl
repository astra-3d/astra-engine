// The solid things that were drawn before: how deep they are, and the picture in smaller and
// smaller versions.
@group(2) @binding(0) var solid_depth: texture_depth_2d;
@group(2) @binding(1) var solid_picture: texture_2d<f32>;
@group(2) @binding(2) var solid_sampler: sampler;
@group(2) @binding(6) var haze_volume: texture_3d<f32>;

fn on_screen(place: vec3f) -> vec2f {
    let clip = view.view_projection * vec4f(place, 1.0);
    return clip.xy / max(clip.w, 1e-4) * vec2f(0.5, -0.5) + 0.5;
}

fn depth_behind(uv: vec2f) -> f32 {
    let size = textureDimensions(solid_depth);
    return textureLoad(solid_depth, clamp(vec2i(uv * vec2f(size)), vec2i(), vec2i(size) - 1), 0);
}

// The haze in front of something at a pixel.
fn haze_before_it(pixel: vec2f, far: f32) -> vec4f {
    if view.hazes == 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    return haze_in(haze_volume, solid_sampler, pixel / vec2f(textureDimensions(solid_depth)), far);
}

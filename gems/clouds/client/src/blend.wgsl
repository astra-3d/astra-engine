// Puts two pictures for reflections together, as they look from where the camera is now. Needs
// the parts of the air.

struct Blend {
    // From the eyes of both pictures to the eye of now, in the pattern of the clouds, in metres.
    // Then how much of the newer picture there is.
    to_old: vec3f,
    part: f32,
    to_new: vec3f,
    // Of the eye of now over the ground, and of the clouds, in kilometres. The eye is under it.
    height: f32,
    clouds: f32,
}

@group(1) @binding(0) var<uniform> blend: Blend;
@group(1) @binding(1) var old_picture: texture_2d<f32>;
@group(1) @binding(2) var new_picture: texture_2d<f32>;
@group(1) @binding(3) var old_heights: texture_2d<f32>;
@group(1) @binding(4) var new_heights: texture_2d<f32>;
@group(1) @binding(5) var picture_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn blended(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(picture_out);
    if any(id.xy >= size) {
        return;
    }
    let direction = disc_way((vec2f(id.xy) + 0.5) / vec2f(size));
    let new_place = place_in(new_heights, direction, blend.to_new);
    var found = textureSampleLevel(new_picture, smooth_sampler, new_place, 0.0);
    if blend.part < 1.0 {
        let old_place = place_in(old_heights, direction, blend.to_old);
        let old = textureSampleLevel(old_picture, smooth_sampler, old_place, 0.0);
        found = mix(old, found, blend.part);
    }
    textureStore(picture_out, id.xy, found);
}

// Where a picture has the cloud that is now in this direction. How high that is stands in the
// picture itself, so the place is found in three steps.
fn place_in(heights: texture_2d<f32>, direction: vec3f, to_now: vec3f) -> vec2f {
    let b = (GROUND + blend.height) * direction.y;
    var height = blend.clouds;
    var at = vec2f(0.0);
    for (var i = 0; i < 3; i++) {
        let c = (height - blend.height) * (2.0 * GROUND + height + blend.height);
        let place = direction * (sqrt(max(b * b + c, 0.0)) - b) * 1000.0;
        at = disc_place(normalize(place + to_now));
        // Between clouds it is the usual height.
        let there = textureSampleLevel(heights, smooth_sampler, at, 0.0).rg;
        height = (there.r + blend.clouds * 0.03) / (there.g + 0.03);
    }
    return at;
}

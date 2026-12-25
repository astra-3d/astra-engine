// What the WGSL of a kind can call, wherever it is drawn. Whoever uses it has `materials`,
// `material_words`, `texture_sampler` and `textures`, and a `view`.

struct Material {
    base_color: vec4f,
    texture: u32,
    roughness: f32,
    metallic: f32,
    roughness_metallic_texture: u32,
    // Where its own values begin in `material_words`.
    words: u32,
    kind: u32,
    normal_texture: u32,
    normal_strength: f32,
}

// What kinds can call. A place that is not there gives a value that does no harm.
fn own_word(material: u32, word: u32) -> u32 {
    return material_words[materials[material].words + word];
}

fn own_number(material: u32, word: u32) -> f32 {
    return bitcast<f32>(own_word(material, word));
}

fn own_color(material: u32, word: u32) -> vec3f {
    return vec3f(own_number(material, word), own_number(material, word + 1u), own_number(material, word + 2u));
}

fn own_texture(material: u32, word: u32) -> u32 {
    return own_word(material, word);
}

fn look_up(texture: u32, uv: vec2f) -> vec4f {
    return textureSample(textures[min(texture, 1023u)], texture_sampler, uv);
}

// The same where it is known how fast the coordinates change from pixel to pixel.
fn look_up_at(texture: u32, uv: vec2f, across: vec2f, down: vec2f) -> vec4f {
    return textureSampleGrad(textures[min(texture, 1023u)], texture_sampler, uv, across, down);
}

// The finest version, also for corners.
fn look_up_still(texture: u32, uv: vec2f) -> vec4f {
    return textureSampleLevel(textures[min(texture, 1023u)], texture_sampler, uv, 0.0);
}

// Where a pixel is in the picture, from 0 at the left and the top to 1.
fn in_picture(at: Pixel) -> vec2f {
    let clip = view.view_projection * vec4f(at.near, 1.0);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}

// The same in pixels from the middle.
fn pixel_of(at: Pixel) -> vec2f {
    let m = view.view_projection;
    let clip = m * vec4f(at.near, 1.0);
    let wide = vec2f(length(vec3f(m[0].x, m[1].x, m[2].x)), length(vec3f(m[0].y, m[1].y, m[2].y)));
    return clip.xy / (clip.w * wide * view.detail);
}

fn sun_way() -> vec3f { return view.sun_direction; }
fn sun_light() -> vec3f { return view.sun_color; }
fn sky_light() -> vec3f { return view.ambient; }

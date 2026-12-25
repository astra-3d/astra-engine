// Brings the light of the scene to what a screen can show.

struct Look {
    exposure: f32,
    is_plain: u32,
    // How much of the light is scattered.
    glow: f32,
}

@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var colors: texture_2d<f32>;
// The picture as a lens scatters it, half as large.
@group(0) @binding(2) var scattered: texture_2d<f32>;
@group(0) @binding(3) var between: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen.
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// "PBR Neutral" by the Khronos Group. Colours that a screen can show stay nearly as they
// are, and only brighter ones are pressed together and turn white.
fn neutral(light: vec3f) -> vec3f {
    let start = 0.8 - 0.04;
    let least = min(light.r, min(light.g, light.b));
    let offset = select(0.04, least - 6.25 * least * least, least < 0.08);
    let color = light - offset;
    let peak = max(color.r, max(color.g, color.b));
    if peak < start {
        return color;
    }
    let room = 1.0 - start;
    let new_peak = 1.0 - room * room / (peak + room - start);
    let white = 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0);
    return mix(color * new_peak / peak, vec3f(new_peak), white);
}

fn encode(linear: vec3f) -> vec3f {
    let bright = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(bright, linear * 12.92, linear <= vec3f(0.0031308));
}

fn decode(encoded: vec3f) -> vec3f {
    let bright = pow((encoded + 0.055) / 1.055, vec3f(2.4));
    return select(bright, encoded / 12.92, encoded <= vec3f(0.04045));
}

// Between 0 and 1, and different for neighbours ("interleaved gradient noise").
fn noise(pixel: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715))));
}

struct Shown {
    // Linear, and multiplied by how much is covered.
    color: vec4f,
    // From 0 to 1, in even steps for the eye.
    brightness: f32,
}

fn show(position: vec4f) -> Shown {
    var texel = textureLoad(colors, vec2i(position.xy), 0);
    if look.glow > 0.0 {
        let uv = position.xy / vec2f(textureDimensions(colors));
        texel = mix(texel, vec4f(textureSampleLevel(scattered, between, uv, 0.0).rgb, texel.a), look.glow);
    }
    let light = max(texel.rgb * look.exposure, vec3f(0.0));
    if look.is_plain != 0u {
        return Shown(vec4f(light, texel.a), 0.0);
    }
    // Less than one step of the screen, so that skies have no visible bands.
    let grain = (noise(position.xy) - 0.5) / 255.0;
    let shown = encode(saturate(neutral(light)));
    let brightness = dot(shown, vec3f(0.299, 0.587, 0.114)) * texel.a;
    return Shown(vec4f(decode(saturate(shown + grain)) * texel.a, texel.a), brightness);
}

@fragment
fn to_screen(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return show(position).color;
}

struct Stored {
    @location(0) color: vec4f,
    @location(1) brightness: f32,
}

// For the shader that smooths the edges.
@fragment
fn to_textures(@builtin(position) position: vec4f) -> Stored {
    let shown = show(position);
    return Stored(shown.color, shown.brightness);
}

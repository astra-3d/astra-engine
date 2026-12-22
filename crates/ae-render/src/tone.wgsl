// Brings the light of the scene to what a screen can show.

struct Look {
    exposure: f32,
    is_plain: u32,
}

@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var colors: texture_2d<f32>;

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

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let texel = textureLoad(colors, vec2i(position.xy), 0);
    let light = max(texel.rgb * look.exposure, vec3f(0.0));
    if look.is_plain != 0u {
        return vec4f(light, texel.a);
    }
    // Less than one step of the screen, so that skies have no visible bands.
    let grain = (noise(position.xy) - 0.5) / 255.0;
    let shown = encode(saturate(neutral(light))) + grain;
    return vec4f(decode(saturate(shown)) * texel.a, texel.a);
}

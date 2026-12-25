// A picture with smaller versions, looked up somewhere between them.
fn blurred(picture: texture_2d<f32>, between: sampler, uv: vec2f, blur: f32) -> vec4f {
    let most = f32(textureNumLevels(picture) - 1u);
    let level = clamp(blur, 0.0, 1.0) * most;
    if level <= 0.0 {
        return textureSampleLevel(picture, between, uv, 0.0);
    }
    let first = floor(level);
    let part = level - first;
    // Of the largest one the sampler is enough, as its squares are pixels.
    var out: vec4f;
    if first == 0.0 {
        out = textureSampleLevel(picture, between, uv, 0.0);
    } else {
        out = soft(picture, between, uv, first);
    }
    if part > 0.0 {
        out = mix(out, soft(picture, between, uv, first + 1.0), part);
    }
    return out;
}

// One of the versions. Four look-ups hide its squares, as a cubic curve of weights would. This has
// to know its real size: with one between two versions, there are rings where the blur changes.
fn soft(picture: texture_2d<f32>, between: sampler, uv: vec2f, level: f32) -> vec4f {
    let size = vec2f(textureDimensions(picture, i32(level)));
    let place = uv * size - 0.5;
    let whole = floor(place);
    let f = place - whole;
    let g = 1.0 - f;
    let a = g * g * g / 6.0;
    let b = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let d = f * f * f / 6.0;
    let c = 1.0 - a - b - d;
    let low = a + b;
    let high = c + d;
    let p = (whole - 0.5 + b / low) / size;
    let q = (whole + 1.5 + d / high) / size;
    return low.y * (low.x * textureSampleLevel(picture, between, p, level)
        + high.x * textureSampleLevel(picture, between, vec2f(q.x, p.y), level))
        + high.y * (low.x * textureSampleLevel(picture, between, vec2f(p.x, q.y), level)
        + high.x * textureSampleLevel(picture, between, q, level));
}

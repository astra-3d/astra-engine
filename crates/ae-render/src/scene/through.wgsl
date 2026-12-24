// See-through surfaces, with `veil.wgsl` and `opaque.wgsl`. They are drawn three times: how near and
// far they are, how much light they take away, and what they look like.

// The solid things behind them: how deep they are, and the picture in smaller and smaller versions.
@group(2) @binding(0) var solid_depth: texture_depth_2d;
@group(2) @binding(1) var solid_picture: texture_2d<f32>;
@group(2) @binding(2) var solid_sampler: sampler;
@group(2) @binding(3) var veil_ends: texture_2d<f32>;
@group(2) @binding(4) var veil_sums: texture_2d<f32>;

const LEAST_LEFT: f32 = 0.001;

fn on_screen(place: vec3f) -> vec2f {
    let clip = view.view_projection * vec4f(place, 1.0);
    return clip.xy / max(clip.w, 1e-4) * vec2f(0.5, -0.5) + 0.5;
}

fn depth_behind(uv: vec2f) -> f32 {
    let size = textureDimensions(solid_depth);
    return textureLoad(solid_depth, clamp(vec2i(uv * vec2f(size)), vec2i(), vec2i(size) - 1), 0);
}

// How many metres it is along the look to the next solid thing.
fn gap(at: Pixel) -> f32 {
    let clip = view.view_projection * vec4f(at.near, 1.0);
    let depth = depth_behind(clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5);
    return max(clip.z / max(depth, 1e-9) / clip.w - 1.0, 0.0) * at.far;
}

// The solid things behind it, moved by a part of the picture. `blur` is from 0 to 1.
fn picture_behind(at: Pixel, way: vec2f, blur: f32) -> vec3f {
    return blurred(solid_picture, solid_sampler, on_screen(at.near) + way, blur).rgb;
}

// How a surface changes the light from behind it, and what it sends itself.
struct Veil {
    through: vec3f,
    light_share: f32,
    straight: f32,
}

fn veil_of(at: Pixel, looks: Surface) -> Veil {
    let normal = looks.normal * inverseSqrt(max(dot(looks.normal, looks.normal), 1e-20));
    // What is seen at a flat angle mirrors more.
    let missing = 1.0 - min(abs(dot(normal, at.eye)), 1.0);
    let mirrored = 0.04 + 0.96 * missing * missing * missing * missing * missing;
    let here = clamp(looks.opacity, 0.0, 1.0);
    let clear = clamp(looks.through, vec3f(), vec3f(1.0)) * (1.0 - mirrored);
    return Veil(1.0 - here * (1.0 - clear), here, mirrored);
}

fn taken(through: vec3f) -> f32 {
    return -log(max(dot(through, vec3f(0.2126, 0.7152, 0.0722)), LEAST_LEFT));
}

fn seen_from(in: VertexOut, is_front: bool) -> Pixel {
    var at = pixel(in);
    if BOTH_SIDES && !is_front {
        at.normal = -at.normal;
    }
    return at;
}

@fragment
fn veil_ends_here(in: VertexOut) -> @location(0) vec4f {
    let depth = in.position.z * VEIL_SCALE;
    return vec4f(depth, -depth, 0.0, 0.0);
}

struct Taken {
    @location(0) sums: vec4f,
    @location(1) through: vec4f,
    // The way that the picture behind it is moved, and how much it is blurred.
    @location(2) bent: vec4f,
}

@fragment
fn veil_taken(in: VertexOut, @builtin(front_facing) is_front: bool) -> Taken {
    let at = seen_from(in, is_front);
    let looks = surface(at);
    let veil = veil_of(at, looks);
    let ends = textureLoad(veil_ends, vec2i(in.position.xy), 0).xy;
    var out: Taken;
    out.sums = veil_share(veil_place(ends, in.position.z)) * taken(veil.through);
    out.through = vec4f(veil.through, 1.0);
    var way = vec2f();
    if looks.bend != 0.0 {
        // Where a ray leaves something so thick, beside where it would without it.
        let bent = refract(-at.eye, normalize(looks.normal), 1.0 / max(1.0 + looks.bend, 0.1));
        let straight = on_screen(at.near - at.eye * looks.thick);
        way = clamp(on_screen(at.near + bent * looks.thick) - straight, vec2f(-0.3), vec2f(0.3));
    }
    out.bent = vec4f(way, clamp(looks.blur, 0.0, 1.0), 0.0) * veil.light_share;
    return out;
}

@fragment
fn veil_light(in: VertexOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    let at = seen_from(in, is_front);
    var looks = surface(at);
    let veil = veil_of(at, looks);
    let pixel = vec2i(in.position.xy);
    let place = veil_place(textureLoad(veil_ends, pixel, 0).xy, in.position.z);
    let sums = textureLoad(veil_sums, pixel, 0);
    // Not what it takes away itself.
    let own = taken(veil.through) * veil_sum(veil_share(place), place);
    let left = exp(-max(veil_sum(sums, place) - own, 0.0));
    // Light that goes through does not come back as colour.
    looks.color *= 1.0 - clamp(looks.through, vec3f(), vec3f(1.0));
    let sent = max(looks.light, vec3f());
    looks.light = view.ambient * veil.straight * (1.0 - clamp(looks.roughness, 0.0, 1.0));
    return vec4f((lit(at, looks, in.place) * veil.light_share + sent) * left, 0.0);
}

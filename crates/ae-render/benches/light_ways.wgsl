// A village that is only calculated, and four ways to find the lamps at a place.

const PI = 3.14159265;

struct Frame {
    camera: vec3f,
    count: u32,
    right: vec3f,
    words: u32,
    up: vec3f,
    slab_scale: f32,
    ahead: vec3f,
    slab_offset: f32,
    // Half the picture at a distance of 1, and its size in pixels.
    half: vec2f,
    size: vec2f,
}

struct Lamp {
    place: vec3f,
    inverse_range: f32,
    color: vec3f,
    radius: f32,
    // In the space of the camera, for the assignment on the GPU.
    ball: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> lamps: array<Lamp>;
// What it holds depends on the way.
@group(0) @binding(2) var<storage, read> across: array<u32>;
@group(0) @binding(3) var<storage, read> along: array<u32>;
@group(0) @binding(4) var<storage, read_write> made: array<u32>;
@group(1) @binding(0) var places: texture_2d<f32>;
@group(1) @binding(1) var normals: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

struct Seen {
    @location(0) place: vec4f,
    @location(1) normal: vec4f,
}

// Houses of 10 x 6 x 8 metres, one in each square of 32 metres, on level ground.
@fragment
fn village(@builtin(position) pixel: vec4f) -> Seen {
    let at = (pixel.xy / frame.size * 2.0 - 1.0) * vec2f(frame.half.x, -frame.half.y);
    let ray = normalize(frame.ahead + frame.right * at.x + frame.up * at.y);
    let eye = frame.camera;
    var far = 1e9;
    var normal = vec3f(0.0);
    if ray.y < 0.0 {
        far = -eye.y / ray.y;
        normal = vec3f(0.0, 1.0, 0.0);
    }
    // From one square to the next.
    var start = 0.0;
    if eye.y > 6.0 && ray.y < 0.0 {
        start = (6.0 - eye.y) / ray.y;
    }
    for (var i = 0; i < 128; i++) {
        let middle = (floor((eye.xz + ray.xz * (start + 0.01)) / 32.0) + 0.5) * 32.0;
        let house = vec3f(middle.x, 3.0, middle.y);
        let half = vec3f(5.0, 3.0, 4.0);
        let one = (house - half - eye) / ray;
        let two = (house + half - eye) / ray;
        let near = min(one, two);
        let enter = max(near.x, max(near.y, near.z));
        let leave = min(max(one.x, two.x), min(max(one.y, two.y), max(one.z, two.z)));
        if enter < leave && enter > 0.0 && enter < far {
            far = enter;
            normal = -sign(ray) * vec3f(near == vec3f(enter));
        }
        let edge = (vec2f(middle) + sign(ray.xz) * 16.0 - eye.xz) / ray.xz;
        start = min(edge.x, edge.y);
        if start > far || start > 4000.0 {
            break;
        }
    }
    if far > 1e8 {
        return Seen(vec4f(0.0), vec4f(0.0));
    }
    return Seen(vec4f(ray * far, 1.0), vec4f(normal, 0.0));
}

fn reflect_one(normal: vec3f, eye: vec3f, sun: vec3f, color: vec3f, roughness: f32) -> vec3f {
    let n_sun = dot(normal, sun);
    if n_sun <= 0.0 {
        return vec3f(0.0);
    }
    let n_eye = max(dot(normal, eye), 1e-4);
    let half = normalize(sun + eye);
    let n_half = max(dot(normal, half), 0.0);
    let a = roughness * roughness;
    let spread = n_half * n_half * (a * a - 1.0) + 1.0;
    let distribution = a * a / (PI * spread * spread);
    let k = a * 0.5;
    let shadowing = 0.25 / ((n_sun * (1.0 - k) + k) * (n_eye * (1.0 - k) + k));
    let fresnel = 0.04 + 0.96 * pow(1.0 - max(dot(eye, half), 0.0), 5.0);
    return ((1.0 - fresnel) * color + PI * distribution * shadowing * fresnel) * n_sun;
}

struct Ground {
    place: vec3f,
    normal: vec3f,
    eye: vec3f,
}

fn lit(index: u32, ground: Ground) -> vec3f {
    let lamp = lamps[index];
    let way = lamp.place - ground.place;
    let far = dot(way, way);
    let part = far * lamp.inverse_range;
    if part >= 1.0 {
        return vec3f(0.0);
    }
    let end = 1.0 - part * part;
    let strength = end * end / max(far, lamp.radius * lamp.radius);
    let toward = way * inverseSqrt(far);
    return reflect_one(ground.normal, ground.eye, toward, vec3f(0.4, 0.35, 0.3), 0.7) * lamp.color * strength;
}

fn cell(place: vec3f) -> vec3f {
    let depth = max(dot(place, frame.ahead), 1e-3);
    let at = vec2f(dot(place, frame.right), dot(place, frame.up)) / (depth * frame.half);
    return vec3f(saturate(at * 0.5 + 0.5), log2(depth) * frame.slab_scale + frame.slab_offset);
}

fn seen(pixel: vec4f) -> Ground {
    let place = textureLoad(places, vec2i(pixel.xy), 0);
    let normal = textureLoad(normals, vec2i(pixel.xy), 0).xyz;
    if place.w == 0.0 {
        discard;
    }
    return Ground(place.xyz, normal, -normalize(place.xyz));
}

@fragment
fn dark(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    return vec4f(reflect_one(ground.normal, ground.eye, vec3f(0.6, 0.8, 0.0), vec3f(0.4, 0.35, 0.3), 0.7), 1.0);
}

// All of them.
@fragment
fn all(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    var sum = vec3f(0.0);
    for (var i = 0u; i < frame.count; i++) {
        sum += lit(i, ground);
    }
    return vec4f(sum, 1.0);
}

override GRID_X = 32u;
override GRID_Y = 18u;
override GRID_Z = 24u;

// Lists for the cells of a grid.
@fragment
fn lists(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(GRID_Z) {
        let xy = min(vec2u(at.xy * vec2f(f32(GRID_X), f32(GRID_Y))), vec2u(GRID_X - 1u, GRID_Y - 1u));
        let index = (u32(at.z) * GRID_Y + xy.y) * GRID_X + xy.x;
        let first = across[index];
        let end = across[index + 1u];
        for (var i = first; i < end; i++) {
            sum += lit(along[i], ground);
        }
    }
    return vec4f(sum, 1.0);
}

// Bits for the cells of a grid, made on the GPU.
@fragment
fn grid(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(GRID_Z) {
        let xy = min(vec2u(at.xy * vec2f(f32(GRID_X), f32(GRID_Y))), vec2u(GRID_X - 1u, GRID_Y - 1u));
        let index = ((u32(at.z) * GRID_Y + xy.y) * GRID_X + xy.x) * frame.words;
        for (var word = 0u; word < frame.words; word++) {
            var bits = across[index + word];
            while bits != 0u {
                sum += lit(word * 32u + firstTrailingBit(bits), ground);
                bits &= bits - 1u;
            }
        }
    }
    return vec4f(sum, 1.0);
}

@compute @workgroup_size(64)
fn assign(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= GRID_X * GRID_Y * GRID_Z {
        return;
    }
    let x = index % GRID_X;
    let y = index / GRID_X % GRID_Y;
    let z = index / (GRID_X * GRID_Y);
    let near = exp2((f32(z) - frame.slab_offset) / frame.slab_scale);
    let far = exp2((f32(z + 1u) - frame.slab_offset) / frame.slab_scale);
    let size = vec2f(f32(GRID_X), f32(GRID_Y));
    let low = (vec2f(vec2u(x, y)) / size * 2.0 - 1.0) * frame.half;
    let high = (vec2f(vec2u(x, y) + 1u) / size * 2.0 - 1.0) * frame.half;
    let least = vec3f(min(low * near, low * far), near);
    let most = vec3f(max(high * near, high * far), far);
    for (var word = 0u; word < frame.words; word++) {
        var bits = 0u;
        let end = min(frame.count - word * 32u, 32u);
        for (var i = 0u; i < end; i++) {
            let ball = lamps[word * 32u + i].ball;
            let way = ball.xyz - clamp(ball.xyz, least, most);
            bits |= select(0u, 1u << i, dot(way, way) <= ball.w * ball.w);
        }
        made[index * frame.words + word] = bits;
    }
}

override TILES_X = 40u;
override TILES_Y = 24u;
override SLABS = 128u;

// Bits for tiles of the picture, and the first and last lamp for each slab of depth.
@fragment
fn bins(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(SLABS) {
        let xy = min(vec2u(at.xy * vec2f(f32(TILES_X), f32(TILES_Y))), vec2u(TILES_X - 1u, TILES_Y - 1u));
        let tile = (xy.y * TILES_X + xy.x) * frame.words;
        let bin = along[u32(at.z)];
        let first = bin & 0xffffu;
        let last = bin >> 16u;
        if first <= last {
            for (var word = first / 32u; word <= last / 32u; word++) {
                var bits = across[tile + word];
                let low = max(first, word * 32u) - word * 32u;
                let high = min(last, word * 32u + 31u) - word * 32u;
                bits &= (0xffffffffu << low) & (0xffffffffu >> (31u - high));
                while bits != 0u {
                    sum += lit(word * 32u + firstTrailingBit(bits), ground);
                    bits &= bits - 1u;
                }
            }
        }
    }
    return vec4f(sum, 1.0);
}

// Bits for tiles of the picture, and bits for each slab of depth.
@fragment
fn slabs(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(SLABS) {
        let xy = min(vec2u(at.xy * vec2f(f32(TILES_X), f32(TILES_Y))), vec2u(TILES_X - 1u, TILES_Y - 1u));
        let tile = (xy.y * TILES_X + xy.x) * frame.words;
        let slab = u32(at.z);
        let range = along[slab];
        let base = SLABS + slab * frame.words;
        for (var word = range & 0xffffu; word < (range >> 16u); word++) {
            var bits = across[tile + word] & along[base + word];
            while bits != 0u {
                sum += lit(word * 32u + firstTrailingBit(bits), ground);
                bits &= bits - 1u;
            }
        }
    }
    return vec4f(sum, 1.0);
}

// The same with one word for each tile and slab that says which of its words are not 0, and
// one loop instead of three.
@fragment
fn heads(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(SLABS) {
        let xy = min(vec2u(at.xy * vec2f(f32(TILES_X), f32(TILES_Y))), vec2u(TILES_X - 1u, TILES_Y - 1u));
        let tile = (xy.y * TILES_X + xy.x) * (frame.words + 1u);
        let slab = u32(at.z) * (frame.words + 1u);
        var words = across[tile] & along[slab];
        var bits = 0u;
        var word = 0u;
        loop {
            if bits == 0u {
                if words == 0u {
                    break;
                }
                word = firstTrailingBit(words);
                words &= words - 1u;
                bits = across[tile + 1u + word] & along[slab + 1u + word];
                if bits == 0u {
                    continue;
                }
            }
            sum += lit(word * 32u + firstTrailingBit(bits), ground);
            bits &= bits - 1u;
        }
    }
    return vec4f(sum, 1.0);
}

@fragment
fn nested(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(SLABS) {
        let xy = min(vec2u(at.xy * vec2f(f32(TILES_X), f32(TILES_Y))), vec2u(TILES_X - 1u, TILES_Y - 1u));
        let tile = (xy.y * TILES_X + xy.x) * (frame.words + 1u);
        let slab = u32(at.z) * (frame.words + 1u);
        var words = across[tile] & along[slab];
        while words != 0u {
            let word = firstTrailingBit(words);
            words &= words - 1u;
            var bits = across[tile + 1u + word] & along[slab + 1u + word];
            while bits != 0u {
                sum += lit(word * 32u + firstTrailingBit(bits), ground);
                bits &= bits - 1u;
            }
        }
    }
    return vec4f(sum, 1.0);
}

// Like `nested`, with what does not depend on the lamp calculated once.
struct Skin {
    n_eye: f32,
    a2: f32,
    k: f32,
    eye_part: f32,
}

fn quick(index: u32, ground: Ground, skin: Skin) -> vec3f {
    let lamp = lamps[index];
    let way = lamp.place - ground.place;
    let far = dot(way, way);
    let part = far * lamp.inverse_range;
    let n_way = dot(ground.normal, way);
    if part >= 1.0 || n_way <= 0.0 {
        return vec3f(0.0);
    }
    let end = 1.0 - part * part;
    let strength = end * end / max(far, lamp.radius * lamp.radius);
    let short = inverseSqrt(far);
    let n_sun = n_way * short;
    let l_eye = dot(way, ground.eye) * short;
    let half = inverseSqrt(max(2.0 + 2.0 * l_eye, 1e-6));
    let n_half = (n_sun + skin.n_eye) * half;
    let miss = 1.0 - (1.0 + l_eye) * half;
    let spread = n_half * n_half * (skin.a2 - 1.0) + 1.0;
    let miss2 = miss * miss;
    let fresnel = 0.04 + 0.96 * miss2 * miss2 * miss;
    let shine = skin.eye_part / (spread * spread * (n_sun * (1.0 - skin.k) + skin.k));
    return ((1.0 - fresnel) * vec3f(0.4, 0.35, 0.3) + shine * fresnel) * lamp.color * (n_sun * strength);
}

@fragment
fn ready(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    let at = cell(ground.place);
    let a = 0.49;
    let n_eye = max(dot(ground.normal, ground.eye), 1e-4);
    let skin = Skin(n_eye, a * a, a * 0.5, 0.25 * a * a / (n_eye * (1.0 - a * 0.5) + a * 0.5));
    var sum = vec3f(0.0);
    if at.z >= 0.0 && at.z < f32(SLABS) {
        let xy = min(vec2u(at.xy * vec2f(f32(TILES_X), f32(TILES_Y))), vec2u(TILES_X - 1u, TILES_Y - 1u));
        let tile = (xy.y * TILES_X + xy.x) * (frame.words + 1u);
        let slab = u32(at.z) * (frame.words + 1u);
        var words = across[tile] & along[slab];
        while words != 0u {
            let word = firstTrailingBit(words);
            words &= words - 1u;
            var bits = across[tile + 1u + word] & along[slab + 1u + word];
            while bits != 0u {
                sum += quick(word * 32u + firstTrailingBit(bits), ground, skin);
                bits &= bits - 1u;
            }
        }
    }
    return vec4f(sum, 1.0);
}

// How many lamps reach each place, and how many are looked at.
@fragment
fn count(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let ground = seen(pixel);
    var reach = 0.0;
    for (var i = 0u; i < frame.count; i++) {
        let way = lamps[i].place - ground.place;
        reach += f32(dot(way, way) * lamps[i].inverse_range < 1.0);
    }
    return vec4f(reach, 0.0, 0.0, 1.0);
}

// Draws solid surfaces lit by the sun and by lamps.

enable wgpu_binding_array;

// Pictures that tell how something is drawn, and not how it looks.
override SHOWS_HOW: bool = false;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> materials: array<Material>;
@group(0) @binding(3) var<storage, read> sectors: array<vec2f>;
@group(0) @binding(4) var shade_map: texture_2d<f32>;
@group(0) @binding(5) var shade_sampler: sampler;
// Four numbers of bones, and four weights.
@group(0) @binding(6) var<storage, read> skins: array<vec2u>;
// Three rows for each bone.
@group(0) @binding(7) var<storage, read> poses: array<vec4f>;
// How shapes that blend move corners, as `shapes.rs` writes it.
@group(0) @binding(8) var<storage, read> shapes: array<u32>;
// For each face, where the list of corner 0 is in `shapes`, the length of the longest way, and how
// much of each shape is seen.
@group(0) @binding(9) var<storage, read> faces: array<u32>;
// What materials have for their kind.
@group(0) @binding(10) var<storage, read> material_words: array<u32>;
// For `grain_vertex` there are the rungs of `grains.rs` in place of `skins`.
@group(0) @binding(6) var<storage, read> rungs: array<u32>;
// The sky, for `sky_around`.
@group(0) @binding(11) var sky_picture: texture_2d<f32>;
@group(0) @binding(12) var sky_sampler: sampler;
@group(0) @binding(13) var shadow_map: texture_depth_2d_array;
@group(0) @binding(14) var shadow_sampler: sampler_comparison;
@group(0) @binding(15) var<uniform> shadows: Shadows;
@group(1) @binding(0) var texture_sampler: sampler;
@group(1) @binding(1) var textures: binding_array<texture_2d<f32>>;

struct VertexIn {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    // From the list that culling wrote. `instance_index` is not used, because on
    // Direct3D 12 it does not reliably include the first instance of an indirect draw. The highest
    // 10 bits of the material are how much of its size it has lost.
    @location(3) slot_and_material: vec2u,
}

struct VertexOut {
    // The same in every pass, so that something can be drawn once more over itself.
    @invariant @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) place: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    // The material, and the slot of the instance or, with `SHOWS_HOW`, a colour.
    @location(3) @interpolate(flat) material_and_thing: vec2u,
    // The place on the thing, in metres, before anything has moved it.
    @location(4) own: vec3f,
}

// A corner that `regolith.wgsl` has put in its place already.
struct PlacedIn {
    @location(0) place: vec3f,
    @location(1) normal: vec2f,
    @location(2) uv: vec2f,
    @location(3) material: u32,
    @location(4) thing: u32,
}

// Where the bones have moved a corner, as the rows of a matrix.
fn bones(pose: u32, corner: u32) -> mat3x4f {
    let skin = skins[corner + bitcast<u32>(poses[pose - 1u].x)];
    let weights = unpack4x8unorm(skin.y);
    var rows = mat3x4f();
    for (var i = 0u; i < 4u; i++) {
        if weights[i] > 0.0 {
            let row = pose + extractBits(skin.x, i * 8u, 8u) * 3u;
            rows += weights[i] * mat3x4f(poses[row], poses[row + 1u], poses[row + 2u]);
        }
    }
    return rows;
}

struct Corner {
    place: vec3f,
    facing: vec3f,
}

// Where the shapes of a face have moved a corner. Most corners have few shapes or none.
fn blend(face: u32, corner: u32, still: Corner) -> Corner {
    var moved = still;
    let list = corner + faces[face - 2u];
    let far = bitcast<f32>(faces[face - 1u]);
    let end = shapes[list + 1u];
    for (var i = shapes[list]; i < end; i += 3u) {
        let second = shapes[i + 1u];
        let much = bitcast<f32>(faces[face + (second >> 16u)]);
        if much != 0.0 {
            let way = vec3f(unpack2x16snorm(shapes[i]), unpack2x16snorm(second).x);
            moved.place += way * (much * far);
            let bits = bitcast<i32>(shapes[i + 2u]);
            let bend = vec3f(vec3i(extractBits(bits, 0u, 10u), extractBits(bits, 10u, 10u), extractBits(bits, 20u, 10u)));
            moved.facing += bend * (much * 2.0 / 511.0);
        }
    }
    return moved;
}

@vertex
fn vertex(in: VertexIn, @builtin(vertex_index) corner: u32) -> VertexOut {
    let instance = instances[in.slot_and_material.x];
    var position = in.position;
    var facing = in.normal;
    if instance.pose != 0u {
        let face = bitcast<u32>(poses[instance.pose - 1u].z) >> 2u;
        if face != 0u {
            let moved = blend(face, corner, Corner(position, facing));
            position = moved.place;
            facing = moved.facing;
        }
        let rows = bones(instance.pose, corner);
        position = vec4f(position, 1.0) * rows;
        facing = normalize(vec4f(facing, 0.0) * rows);
    }
    position *= 1.0 - f32(in.slot_and_material.y >> 22u) / 1023.0;
    // Normals need the inverse transpose, which these cross products are up to a factor.
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    var out: VertexOut;
    out.place = place(instance, sectors[instance.sector], position, view.camera);
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.normal = normalize(vec3f(
        dot(cross(y, z), facing),
        dot(cross(z, x), facing),
        dot(cross(x, y), facing),
    ));
    out.uv = in.uv;
    out.material_and_thing = vec2u(in.slot_and_material.y & 0x3fffffu, in.slot_and_material.x);
    if SHOWS_HOW {
        out.material_and_thing.y = 0xff2e2e2eu;
    }
    if WANTS_OWN || MOVES {
        out.own = in.position * scale_of(instance);
    }
    return finished(out);
}

// How long the axes of an instance are.
fn scale_of(instance: Instance) -> vec3f {
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    return vec3f(length(m[0]), length(m[1]), length(m[2]));
}

// A direction in the world as one on the thing.
fn to_own(thing: u32, way: vec3f) -> vec3f {
    let instance = instances[thing];
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    return vec3f(dot(m[0], way), dot(m[1], way), dot(m[2], way)) / scale_of(instance);
}

// A direction on the thing as one in the world.
fn from_own(thing: u32, way: vec3f) -> vec3f {
    let instance = instances[thing];
    let own = way / scale_of(instance);
    return vec3f(dot(instance.row_x.xyz, own), dot(instance.row_y.xyz, own), dot(instance.row_z.xyz, own));
}

fn pixel(in: VertexOut) -> Pixel {
    var at: Pixel;
    at.near = in.place;
    at.world = view.origin + in.place;
    at.far = length(in.place);
    at.eye = -in.place / max(at.far, 1e-30);
    at.normal = normalize(in.normal);
    at.uv = in.uv;
    at.time = view.time;
    at.material = in.material_and_thing.x;
    at.thing = in.material_and_thing.y;
    at.own = in.own;
    at.layers_1 = vec4f(1.0, 0.0, 0.0, 0.0);
    return at;
}

// Not further than culling expects.
fn way_of(at: Pixel) -> vec3f {
    let way = moved(at);
    return way * min(1.0, REACH / max(length(way), 1e-6));
}

// A corner where its material moves it.
fn finished(corner: VertexOut) -> VertexOut {
    var out = corner;
    if MOVES && !SHOWS_HOW {
        let at = pixel(corner);
        let way = way_of(at);
        // Where two places beside it go tells how the surface is turned.
        let side = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(at.normal.y) > 0.7);
        let a = normalize(cross(side, at.normal));
        let b = cross(at.normal, a);
        var turned = array(vec3f(), vec3f());
        for (var i = 0; i < 2; i++) {
            let step = select(b, a, i == 0) * 0.1;
            var beside = at;
            beside.near += step;
            beside.world += step;
            beside.own += to_own(at.thing, step);
            turned[i] = step + way_of(beside) - way;
        }
        out.place += way;
        out.position = view.view_projection * vec4f(out.place, 1.0);
        out.normal = normalize(cross(turned[0], turned[1]));
    }
    return out;
}

// A direction from its place on a folded square.
fn unfold(flat_: vec2f) -> vec3f {
    var normal = vec3f(flat_, 1.0 - abs(flat_.x) - abs(flat_.y));
    let under = max(-normal.z, 0.0);
    normal.x += select(under, -under, normal.x >= 0.0);
    normal.y += select(under, -under, normal.y >= 0.0);
    return normalize(normal);
}

// A corner of a cell that `grains.wgsl` has found: the slot of the instance, where the cell is, how
// far it has come with how much of its size is left, and the material with what is shown.
@vertex
fn grain_vertex(@location(0) what: vec4u, @builtin(vertex_index) number: u32) -> VertexOut {
    var out: VertexOut;
    let head = what.y;
    let triangle = number / 3u;
    if triangle >= (rungs[head + 10u] & 0x7fffu) {
        // The rest of the cell is empty. Three corners at one place are nothing.
        out.position = vec4f(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let list = rungs[head + rungs[head + 9u] + triangle];
    // Those of a cell in which nothing moves have half as many words.
    let is_still = (rungs[head + 10u] & 0x8000u) != 0u;
    let size = select(6u, 3u, is_still);
    let at = head + rungs[head + 8u] + extractBits(list, (number % 3u) * 10u, 10u) * size;
    let how = unpack2x16unorm(what.z);
    let first = vec3(rungs[at], rungs[at + 1u], rungs[at + 2u]);
    let now = vec3f(vec3u(first.x & 0xffffu, first.x >> 16u, first.y & 0xffffu));
    var then = now;
    var facing: vec3f;
    var texture: array<vec2f, 2>;
    if is_still {
        facing = unfold(unpack4x8snorm(first.y).zw);
        texture[0] = unpack2x16float(first.z);
        texture[1] = texture[0];
    } else {
        then = vec3f(vec3u(first.y >> 16u, first.z & 0xffffu, first.z >> 16u));
        let ways = unpack4x8snorm(rungs[at + 3u]);
        facing = mix(unfold(ways.xy), unfold(ways.zw), how.x);
        texture[0] = unpack2x16float(rungs[at + 4u]);
        texture[1] = unpack2x16float(rungs[at + 5u]);
    }
    let origin = bitcast<vec3f>(vec3u(rungs[head + 4u], rungs[head + 5u], rungs[head + 6u]));
    let on_mesh = (origin + mix(now, then, how.x) * bitcast<f32>(rungs[head + 7u])) * how.y;
    if (list & 0x40000000u) != 0u {
        // Not the same place in a texture for all at once.
        let turn = fract(f32(list & 0x3ffu) * 0.618 + f32(triangle) * 0.271);
        out.uv = select(texture[0], texture[1], how.x > 0.25 + 0.5 * turn);
    } else {
        out.uv = mix(texture[0], texture[1], how.x);
    }
    let instance = instances[what.x];
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    out.place = place(instance, sectors[instance.sector], on_mesh, view.camera);
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.normal = normalize(vec3f(
        dot(cross(y, z), facing),
        dot(cross(z, x), facing),
        dot(cross(x, y), facing),
    ));
    out.material_and_thing = vec2u(what.w & 0x3fffffu, what.x);
    if SHOWS_HOW {
        var color = vec3f(1.0, 0.45, 0.05) * how.x + 0.12;
        switch what.w >> 22u {
            case 1u: { color = color_of(head * 131u + triangle); }
            case 2u: { color = color_of(head); }
            case 3u: { color = detail_color(bitcast<f32>(rungs[head + 11u])); }
            default: {}
        }
        out.material_and_thing.y = pack4x8unorm(vec4f(color, 1.0));
    }
    if WANTS_OWN || MOVES {
        out.own = on_mesh * scale_of(instance);
    }
    return finished(out);
}

@vertex
fn placed_vertex(in: PlacedIn) -> VertexOut {
    var out: VertexOut;
    out.place = in.place;
    out.position = view.view_projection * vec4f(in.place, 1.0);
    out.normal = unfold(in.normal);
    out.uv = in.uv;
    out.material_and_thing = vec2u(in.material, in.thing);
    if (WANTS_OWN || MOVES) && !SHOWS_HOW {
        // Back to where it is on its mesh.
        let instance = instances[in.thing];
        out.own = to_own(in.thing, in.place - place(instance, sectors[instance.sector], vec3f(), view.camera));
    }
    return finished(out);
}

// How something is drawn, and not how it looks.
@fragment
fn shown(in: VertexOut) -> @location(0) vec4f {
    let facing = dot(normalize(in.normal), normalize(-in.place));
    let color = unpack4x8unorm(in.material_and_thing.y).rgb;
    return vec4f(color * (0.4 + 0.6 * max(facing, 0.0)), 1.0);
}

// The surface in the light of the sun and of lamps.
fn lit(at: Pixel, looks: Surface, place: vec3f) -> vec3f {
    var side = at.normal;
    if HAS_INSIDE && looks.thin > 0.0 && dot(side, view.sun_direction) < 0.0 {
        // The light comes through it from behind.
        side = -side;
    }
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, place)
        * sun_shadow(shadow_map, shadow_sampler, shadows, view.sun_direction, place, side);
    var top: Mirrored;
    let around = around_and_top(at, looks, &top) + max(looks.light, vec3f());
    if IS_LAYERED {
        let layers = layered(at, looks);
        var light = around + reflect_layers(layers, at.eye, view.sun_direction, 0.0) * view.sun_color * reached;
        var walk = lights_at(place);
        loop {
            let index = next_light(&walk);
            if index == NO_LIGHT {
                break;
            }
            let lamp = light_here(index, place);
            light += reflect_layers(layers, at.eye, lamp.toward, lamp.size) * lamp.color;
        }
        return light;
    }
    let color = max(looks.color, vec3f());
    // A perfect mirror would show the sun as a point of infinite brightness.
    let roughness = clamp(looks.roughness, 0.05, 1.0);
    let metallic = clamp(looks.metallic, 0.0, 1.0);
    let normal = length_one(looks.normal);
    let sun = reflect_sun(normal, at.eye, view.sun_direction, color, roughness, metallic);
    let lamps = reflect_lights(place, normal, at.eye, color, roughness, metallic);
    return around + sun * view.sun_color * reached + lamps;
}

// What a layer mirrors of the sky: where from, how much of it, how far it is spread, and the light.
struct Mirrored {
    way: vec3f,
    spread: f32,
    share: vec3f,
    light: vec3f,
}

fn mirrored_by(eye: vec3f, normal: vec3f, straight: vec3f, roughness: f32) -> Mirrored {
    let a = roughness * roughness;
    let n_eye = dot(normal, eye);
    // A rough surface sends more of what is above it than of what a mirror would show.
    let way = normalize(mix(2.0 * max(n_eye, 0.0) * normal - eye, normal, a * a));
    let spread = mirror_spread(roughness);
    let share = mirror_share(clamp(n_eye, 0.0, 1.0), straight, roughness);
    if view.mirrors == 0.0 {
        return Mirrored(way, spread, share, plain_sky(view.ambient, way, spread));
    }
    return Mirrored(way, spread, share, sky_around(sky_picture, sky_sampler, view.ground, way, spread));
}

// The even light on something that faces a direction. What faces up has the light of the sky, and a
// wall half of it.
fn dull_around(normal: vec3f) -> vec3f {
    if view.mirrors == 0.0 {
        return view.ambient;
    }
    return mix(view.ground, view.ambient, 0.5 + 0.5 * normal.y);
}

// The light of the sky and of the ground that a surface sends to the eye. `top` is what its
// uppermost layer mirrors.
fn around_and_top(at: Pixel, looks: Surface, top: ptr<function, Mirrored>) -> vec3f {
    if IS_LAYERED {
        return layers_around(layered(at, looks), at.eye, top);
    }
    let color = max(looks.color, vec3f());
    let roughness = clamp(looks.roughness, 0.05, 1.0);
    let metallic = clamp(looks.metallic, 0.0, 1.0);
    let normal = length_one(looks.normal);
    *top = mirrored_by(at.eye, normal, mix(vec3f(0.04), color, metallic), roughness);
    let light = (1.0 - (*top).share) * (1.0 - metallic) * color * dull_around(normal) + (*top).share * (*top).light;
    if view.mirrors != 0.0 {
        return light;
    }
    // Without a sky, dull things have an even light and exactly their colour.
    let smooth_ = 1.0 - smoothstep(0.35, 0.7, roughness);
    (*top).share *= smooth_;
    return mix(color * view.ambient, light, smooth_);
}

// Rough enough for how much the surface bends within a pixel. Otherwise single pixels at the rim of
// smooth things, and on bumps far away, sparkle while something moves.
fn calmed(looks: Surface) -> Surface {
    var out = looks;
    let normal = length_one(looks.normal);
    let x = dpdx(normal);
    let y = dpdy(normal);
    let bend = min(0.25 * (dot(x, x) + dot(y, y)), 0.1);
    let more = select(0.0, bend, bend > 1e-5);
    out.roughness = calm(looks.roughness, more);
    if HAS_COAT {
        out.coat_roughness = calm(looks.coat_roughness, more);
    }
    return out;
}

fn calm(roughness: f32, more: f32) -> f32 {
    let a = roughness * roughness;
    return select(roughness, sqrt(sqrt(min(a * a + more, 1.0))), more > 0.0);
}

// For the map of the shadows, which only has a depth. Kinds without holes do without it.
@fragment
fn casts(in: VertexOut) {
    if HOLES && surface(pixel(in)).opacity < 0.5 {
        discard;
    }
}

@fragment
fn fragment(in: VertexOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    var at = pixel(in);
    if BOTH_SIDES && !is_front {
        at.normal = -at.normal;
    }
    let looks = calmed(surface(at));
    if HOLES && looks.opacity < 0.5 {
        discard;
    }
    return vec4f(lit(at, looks, in.place), 1.0);
}

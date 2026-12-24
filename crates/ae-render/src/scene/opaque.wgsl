// Draws solid surfaces lit by the sun and by lamps.

enable wgpu_binding_array;

struct Material {
    base_color: vec4f,
    texture: u32,
    roughness: f32,
    metallic: f32,
    roughness_metallic_texture: u32,
    // Where its own values begin in `material_words`.
    words: u32,
    kind: u32,
}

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
@group(1) @binding(0) var texture_sampler: sampler;
@group(1) @binding(1) var textures: binding_array<texture_2d<f32>>;

struct VertexIn {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    // From the list that culling wrote. `instance_index` is not used, because on
    // Direct3D 12 it does not reliably include the first instance of an indirect draw.
    @location(3) slot_and_material: vec2u,
}

struct VertexOut {
    @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) place: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) material: u32,
    // Only for views that show how something is drawn.
    @location(4) color: vec4f,
}

// A corner that `regolith.wgsl` has put in its place already.
struct PlacedIn {
    @location(0) place: vec3f,
    @location(1) normal: vec2f,
    @location(2) uv: vec2f,
    @location(3) material: u32,
    @location(4) color: vec4f,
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
    out.material = in.slot_and_material.y;
    out.color = vec4f(0.18, 0.18, 0.18, 1.0);
    return out;
}

@vertex
fn placed_vertex(in: PlacedIn) -> VertexOut {
    var out: VertexOut;
    out.place = in.place;
    out.position = view.view_projection * vec4f(in.place, 1.0);
    var normal = vec3f(in.normal, 1.0 - abs(in.normal.x) - abs(in.normal.y));
    let under = max(-normal.z, 0.0);
    normal.x += select(under, -under, normal.x >= 0.0);
    normal.y += select(under, -under, normal.y >= 0.0);
    out.normal = normalize(normal);
    out.uv = in.uv;
    out.material = in.material;
    out.color = in.color;
    return out;
}

// How something is drawn, and not how it looks.
@fragment
fn shown(in: VertexOut) -> @location(0) vec4f {
    let facing = dot(normalize(in.normal), normalize(-in.place));
    return vec4f(in.color.rgb * (0.4 + 0.6 * max(facing, 0.0)), 1.0);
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

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    var at: Pixel;
    at.world = view.origin + in.place;
    at.far = length(in.place);
    at.eye = -in.place / max(at.far, 1e-30);
    at.normal = normalize(in.normal);
    at.uv = in.uv;
    at.time = view.time;
    at.material = in.material;
    let looks = surface(at);
    let color = max(looks.color, vec3f());
    // A perfect mirror would show the sun as a point of infinite brightness.
    let roughness = clamp(looks.roughness, 0.05, 1.0);
    let metallic = clamp(looks.metallic, 0.0, 1.0);
    let normal = looks.normal * inverseSqrt(max(dot(looks.normal, looks.normal), 1e-20));
    let sun = reflect_sun(normal, at.eye, view.sun_direction, color, roughness, metallic);
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, view.sun_direction, in.place);
    let lamps = reflect_lights(in.place, normal, at.eye, color, roughness, metallic);
    return vec4f(color * view.ambient + sun * view.sun_color * reached + lamps + max(looks.light, vec3f()), 1.0);
}

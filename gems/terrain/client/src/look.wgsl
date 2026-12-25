// Land that looks as a material of the scene says.

enable wgpu_binding_array;

@group(1) @binding(0) var texture_sampler: sampler;
@group(1) @binding(1) var textures: binding_array<texture_2d<f32>>;
@group(2) @binding(0) var<storage, read> materials: array<Material>;
@group(2) @binding(1) var<storage, read> material_words: array<u32>;

// The land does not turn, so its own directions are those of the world.
fn to_own(thing: u32, way: vec3f) -> vec3f { return way; }
fn from_own(thing: u32, way: vec3f) -> vec3f { return way; }

@fragment
fn fragment_look(in: VertexOut) -> @location(0) vec4f {
    if is_hole(in) { discard; }
    var at: Pixel;
    at.near = in.place;
    at.world = view.origin + in.place;
    at.own = at.world;
    at.far = length(in.place);
    at.eye = -in.place / max(at.far, 1e-30);
    // A metre is as large as a texture.
    at.uv = at.world.xz;
    at.time = view.time;
    at.material = terrain.material;
    let found = find(in, at.eye);
    at.normal = found.normal;
    // Rounding leaves the sum a little off.
    let sum = max(dot(found.here.first + found.here.second, vec4f(1.0)), 0.01);
    at.layers_1 = found.here.first / sum;
    at.layers_2 = found.here.second / sum;
    let looks = surface(at);
    let normal = looks.normal * inverseSqrt(max(dot(looks.normal, looks.normal), 1e-20));
    let roughness = clamp(looks.roughness, 0.05, 1.0);
    let metallic = clamp(looks.metallic, 0.0, 1.0);
    let light = shine(in.place, at.eye, normal, max(looks.color, vec3f()), roughness, metallic);
    return vec4f(light + max(looks.light, vec3f()), 1.0);
}

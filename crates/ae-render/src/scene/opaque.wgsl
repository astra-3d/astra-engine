// Draws solid surfaces lit by the sun.

enable wgpu_binding_array;

struct Material {
    base_color: vec4f,
    texture: u32,
    roughness: f32,
    metallic: f32,
    roughness_metallic_texture: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> materials: array<Material>;
@group(0) @binding(3) var<storage, read> sectors: array<vec2f>;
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
}

@vertex
fn vertex(in: VertexIn) -> VertexOut {
    let instance = instances[in.slot_and_material.x];
    // Normals need the inverse transpose, which these cross products are up to a factor.
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    var out: VertexOut;
    out.place = place(instance, sectors[instance.sector], in.position, view.camera);
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.normal = normalize(vec3f(
        dot(cross(y, z), in.normal),
        dot(cross(z, x), in.normal),
        dot(cross(x, y), in.normal),
    ));
    out.uv = in.uv;
    out.material = in.slot_and_material.y;
    return out;
}

const PI = 3.14159265;

// The light of the sun that a surface sends to the eye, for a sun of brightness 1. Dull
// light plus the GGX model for the shine, with the usual approximations.
fn reflect_sun(normal: vec3f, eye: vec3f, sun: vec3f, color: vec3f, roughness: f32, metallic: f32) -> vec3f {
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
    let straight = mix(vec3f(0.04), color, metallic);
    let fresnel = straight + (1.0 - straight) * pow(1.0 - max(dot(eye, half), 0.0), 5.0);
    let dull = (1.0 - fresnel) * (1.0 - metallic) * color;
    // Both parts are multiplied by pi, so that a white surface facing a sun of
    // brightness 1 has brightness 1.
    return (dull + PI * distribution * shadowing * fresnel) * n_sun;
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let material = materials[in.material];
    let texel = textureSample(textures[material.texture], texture_sampler, in.uv);
    let color = material.base_color.rgb * texel.rgb;
    let surface = textureSample(textures[material.roughness_metallic_texture], texture_sampler, in.uv);
    // A perfect mirror would show the sun as a point of infinite brightness.
    let roughness = max(material.roughness * surface.g, 0.05);
    let sun = reflect_sun(
        normalize(in.normal),
        normalize(-in.place),
        view.sun_direction,
        color,
        roughness,
        material.metallic * surface.b,
    );
    return vec4f(color * view.ambient + sun * view.sun_color, 1.0);
}

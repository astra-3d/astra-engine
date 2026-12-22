// Draws solid surfaces lit by the sun.

struct Material {
    base_color: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> materials: array<Material>;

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
    @location(0) normal: vec3f,
    @location(1) @interpolate(flat) material: u32,
}

@vertex
fn vertex(in: VertexIn) -> VertexOut {
    let instance = instances[in.slot_and_material.x];
    // Normals need the inverse transpose, which these cross products are up to a factor.
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    let normal = vec3f(
        dot(cross(y, z), in.normal),
        dot(cross(z, x), in.normal),
        dot(cross(x, y), in.normal),
    );
    var out: VertexOut;
    out.position = view.view_projection * vec4f(place(instance, in.position, view.camera), 1.0);
    out.normal = normal;
    out.material = in.slot_and_material.y;
    return out;
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let material = materials[in.material];
    let light = max(dot(normalize(in.normal), view.sun_direction), 0.0);
    let color = material.base_color.rgb * (view.ambient + view.sun_color * light);
    return vec4f(color, 1.0);
}

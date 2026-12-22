// Layouts shared by culling and drawing. `mod.rs` and `view.rs` have the same ones.

struct View {
    // From places relative to the camera to the screen.
    view_projection: mat4x4f,
    // Pointing inwards, relative to the camera: left, right, bottom, top, near.
    planes: array<vec4f, 5>,
    camera: vec3f,
    instance_count: u32,
    // Towards the sun.
    sun_direction: vec3f,
    sun_color: vec3f,
    ambient: vec3f,
}

struct Instance {
    row_x: vec4f,
    row_y: vec4f,
    row_z: vec4f,
    mesh: u32,
    sector: u32,
    flags: u32,
    material: u32,
}

const LIVE: u32 = 1u;

// The place of a point of an instance, relative to the camera.
fn place(instance: Instance, point: vec3f, camera: vec3f) -> vec3f {
    // The translation comes first, so that large numbers cancel out before they are
    // added to small ones.
    let origin = vec3f(instance.row_x.w, instance.row_y.w, instance.row_z.w) - camera;
    return origin + vec3f(
        dot(instance.row_x.xyz, point),
        dot(instance.row_y.xyz, point),
        dot(instance.row_z.xyz, point),
    );
}

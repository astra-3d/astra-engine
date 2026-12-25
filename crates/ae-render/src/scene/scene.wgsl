// Layouts shared by culling and drawing. `mod.rs` and `view.rs` have the same ones. Needs
// `shade.wgsl`.

struct View {
    // From places relative to the camera to the screen.
    view_projection: mat4x4f,
    // Pointing inwards, relative to the camera: left, right, bottom, top, near.
    planes: array<vec4f, 5>,
    camera: vec3f,
    instance_count: u32,
    // Towards the sun.
    sun_direction: vec3f,
    // How large a pixel is at a distance of one metre, in metres.
    detail: f32,
    sun_color: vec3f,
    // Seconds that the game has shown.
    time: f32,
    ambient: vec3f,
    // How far materials can move corners at most, in metres.
    reach: f32,
    // Where the places relative to the camera begin, in the world. It begins again after 65,536 m.
    origin: vec3f,
    // 1 if there is a picture of the sky to mirror, or 0.
    mirrors: f32,
    // The light that the ground sends up.
    ground: vec3f,
    // 1 if there is haze, or 0.
    hazes: f32,
    shade: Shade,
}

struct Instance {
    row_x: vec4f,
    row_y: vec4f,
    row_z: vec4f,
    mesh: u32,
    sector: u32,
    flags: u32,
    // The first row of its bones, or 0 without a pose.
    pose: u32,
}

const LIVE: u32 = 1u;

// The place of a point of an instance, relative to the camera. `sector` is the way from the
// camera's sector to the instance's.
fn place(instance: Instance, sector: vec2f, point: vec3f, camera: vec3f) -> vec3f {
    // Large numbers cancel out before small ones are added.
    let origin = vec3f(instance.row_x.w, instance.row_y.w, instance.row_z.w) - camera
        + vec3f(sector.x, 0.0, sector.y);
    return origin + vec3f(
        dot(instance.row_x.xyz, point),
        dot(instance.row_y.xyz, point),
        dot(instance.row_z.xyz, point),
    );
}

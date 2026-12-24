// What a kind of material gets for each pixel, and what it gives.

struct Pixel {
    // Where it is in the world, in metres. It begins again after 65,536 m.
    world: vec3f,
    // Towards the camera, with a length of 1, and how far away it is in metres.
    eye: vec3f,
    far: f32,
    normal: vec3f,
    uv: vec2f,
    // Seconds that the game has shown.
    time: f32,
    material: u32,
}

struct Surface {
    // Linear red, green and blue.
    color: vec3f,
    // From 0 for a mirror to 1 for a dull surface.
    roughness: f32,
    // 1 for bare metal.
    metallic: f32,
    normal: vec3f,
    // What it sends out by itself.
    light: vec3f,
    // Has no effect yet.
    opacity: f32,
}

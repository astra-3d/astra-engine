// What a graph gets for each pixel.
struct Pixel {
    // Where it is in the world, in metres.
    world: vec3f,
    // Towards the camera, with a length of 1, and how far away it is in metres.
    eye: vec3f,
    far: f32,
    normal: vec3f,
    uv: vec2f,
    // In seconds.
    time: f32,
    material: u32,
}
// What it gives.
struct Surface {
    color: vec3f,
    roughness: f32,
    metallic: f32,
    normal: vec3f,
    light: vec3f,
    opacity: f32,
}
// The renderer has the real ones. These are only to check a graph without a renderer.
fn own_number(material: u32, word: u32) -> f32 { return f32(material + word); }
fn own_color(material: u32, word: u32) -> vec3f { return vec3f(f32(material + word)); }
fn own_texture(material: u32, word: u32) -> u32 { return material + word; }
fn look_up(texture: u32, uv: vec2f) -> vec4f { return vec4f(uv, f32(texture), 1.0); }

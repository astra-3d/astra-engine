// The renderer has the real ones. These are only to check a graph without a renderer.
fn own_number(material: u32, word: u32) -> f32 { return f32(material + word); }
fn own_color(material: u32, word: u32) -> vec3f { return vec3f(f32(material + word)); }
fn own_texture(material: u32, word: u32) -> u32 { return material + word; }
fn look_up(texture: u32, uv: vec2f) -> vec4f { return vec4f(uv, f32(texture), 1.0); }

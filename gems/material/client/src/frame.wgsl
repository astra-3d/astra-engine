// The renderer has the real ones. These are only to check a graph without a renderer.
fn own_number(material: u32, word: u32) -> f32 { return f32(material + word); }
fn own_color(material: u32, word: u32) -> vec3f { return vec3f(f32(material + word)); }
fn own_texture(material: u32, word: u32) -> u32 { return material + word; }
fn look_up(texture: u32, uv: vec2f) -> vec4f { return vec4f(uv, f32(texture), 1.0); }
fn look_up_at(texture: u32, uv: vec2f, across: vec2f, down: vec2f) -> vec4f { return vec4f(uv + across + down, f32(texture), 1.0); }
fn look_up_still(texture: u32, uv: vec2f) -> vec4f { return vec4f(uv, f32(texture), 1.0); }
fn to_own(thing: u32, way: vec3f) -> vec3f { return way * f32(thing); }
fn from_own(thing: u32, way: vec3f) -> vec3f { return way * f32(thing); }
fn gap(at: Pixel) -> f32 { return at.far; }
fn picture_behind(at: Pixel, way: vec2f, blur: f32) -> vec3f { return vec3f(way, blur) + at.near; }
fn in_picture(at: Pixel) -> vec2f { return at.near.xy; }
fn pixel_of(at: Pixel) -> vec2f { return at.near.xy; }
fn sun_way() -> vec3f { return vec3f(0.0, 1.0, 0.0); }
fn sun_light() -> vec3f { return vec3f(1.0); }
fn sky_light() -> vec3f { return vec3f(1.0); }

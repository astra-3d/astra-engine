// What a kind of material gets for each pixel, and what it gives.

struct Pixel {
    // Where it is in the world, in metres. It begins again after 65,536 m.
    world: vec3f,
    // The same from the camera on, which is exact everywhere.
    near: vec3f,
    // Where it is on the thing, in metres along its own axes. That goes along when it moves.
    own: vec3f,
    // Towards the camera, with a length of 1, and how far away it is in metres.
    eye: vec3f,
    far: f32,
    normal: vec3f,
    uv: vec2f,
    // Seconds that the game has shown.
    time: f32,
    material: u32,
    // The number of the thing, for `to_own` and `from_own`.
    thing: u32,
    // How much there is of each layer of the land. Everything else has only the first.
    layers_1: vec4f,
    layers_2: vec4f,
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
    // Below 0.5 is a hole, for a kind with holes. For a see-through kind, how much there is of it.
    opacity: f32,
    // For kinds with a coat: how much varnish lies over the rest, from 0 to 1, how rough it is, and
    // where it faces.
    coat: f32,
    coat_roughness: f32,
    coat_normal: vec3f,
    // For kinds with fuzz: the colour of fibres that stand up, as of velvet and dust.
    fuzz: vec3f,
    fuzz_roughness: f32,
    // For kinds that are stretched: how much longer the shine is across scratches, from 0 to 1, and
    // the direction in which those go, of any length.
    stretch: f32,
    scratches: vec3f,
    // For kinds with an inside: how far each colour of light wanders below the surface, from 0 to
    // 1. If it is as thin as a leaf, with 1, that much comes through from behind.
    inside: vec3f,
    thin: f32,
    // The rest is only for see-through kinds. How much of each colour of light goes through.
    through: vec3f,
    // How much more slowly light goes through it than through air: 0.5 for glass, 0.33 for water.
    bend: f32,
    // How thick it is, in metres. That only matters for how it bends light.
    thick: f32,
    // How blurred things behind it are, from 0 to 1.
    blur: f32,
}

// Turns a normal as a texture says: x towards larger u, y towards smaller v. It needs how the
// place and the coordinates change from pixel to pixel, `dpdx` and `dpdy` of `near` and `uv`, so a
// mesh does not have to bring tangents.
fn turned(normal: vec3f, near_x: vec3f, near_y: vec3f, uv_x: vec2f, uv_y: vec2f, way: vec3f) -> vec3f {
    let a = cross(near_y, normal);
    let b = cross(normal, near_x);
    // Where u and v grow on the surface. Mirrored textures turn them round by themselves.
    let u = a * uv_x.x + b * uv_y.x;
    let v = a * uv_x.y + b * uv_y.y;
    let long = max(dot(u, u), dot(v, v));
    if long < 1e-30 {
        return normal;
    }
    let size = inverseSqrt(long) * sign(dot(near_x, a));
    let bent = (u * way.x - v * way.y) * size + normal * way.z;
    return bent * inverseSqrt(max(dot(bent, bent), 1e-20));
}

// What the red and green of a texture of normals mean.
fn normal_in(texel: vec2f, strength: f32) -> vec3f {
    let flat_ = (texel * 255.0 - 128.0) / 127.0;
    let up = sqrt(max(1.0 - dot(flat_, flat_), 0.0));
    return vec3f(flat_ * strength, max(up, 0.05));
}

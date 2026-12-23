// The functions of `lights.wgsl` for a world without lamps, so that one shader can be made with
// and without them. The compiler removes all of it.

struct LightHere {
    toward: vec3f,
    far: f32,
    color: vec3f,
    size: f32,
}

struct LightWalk {
    words: u32,
}

const NO_LIGHT = 0xffffffffu;

fn lights_at(place: vec3f) -> LightWalk {
    return LightWalk(0u);
}

fn next_light(walk: ptr<function, LightWalk>) -> u32 {
    return NO_LIGHT;
}

fn light_here(index: u32, place: vec3f) -> LightHere {
    return LightHere(vec3f(0.0, 1.0, 0.0), 1.0, vec3f(0.0), 0.0);
}

fn reflect_lights(place: vec3f, normal: vec3f, eye: vec3f, color: vec3f, roughness: f32, metallic: f32) -> vec3f {
    return vec3f(0.0);
}

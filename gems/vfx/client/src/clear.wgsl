// Scenes without an atmosphere have no loss along the ray.
fn transmission(uv: vec2f, depth: f32) -> f32 {
    return 1.;
}

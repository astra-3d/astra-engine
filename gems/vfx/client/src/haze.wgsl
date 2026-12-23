// The sky pass already added the light of the air once.
fn transmission(uv: vec2f, depth: f32) -> f32 {
    let way = ray_through(uv);
    return haze_before(uv, way, length(way) * depth).a;
}

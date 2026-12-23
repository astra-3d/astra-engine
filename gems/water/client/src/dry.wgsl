// Only depth: water behind the edge of an open boat is not drawn.

@vertex
fn vertex(@location(0) place: vec3f) -> @builtin(position) vec4f {
    return view.view_projection * vec4f(place, 1.0);
}

@fragment
fn fragment() -> @location(0) vec4f {
    return vec4f(0.0);
}

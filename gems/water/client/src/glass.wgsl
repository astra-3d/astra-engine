// The water at the glass of the camera, seen from straight above: how high it is there. Needs
// `layout.wgsl`.

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(2) var<storage, read> points: array<Point>;
// Half of what the picture shows, in metres.
@group(0) @binding(1) var<uniform> glass: vec4f;

struct Seen {
    @builtin(position) position: vec4f,
    // Relative to the camera.
    @location(0) height: f32,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @location(0) square_index: u32) -> Seen {
    let place = points[square_index * SIDE * SIDE + index].place;
    // The highest water counts, where a wave falls over.
    let up = clamp(0.5 + place.y * 0.01, 0.0, 1.0);
    return Seen(vec4f(place.x / glass.x, -place.z / glass.x, up, 1.0), place.y);
}

@fragment
fn fragment(in: Seen) -> @location(0) f32 {
    return in.height;
}

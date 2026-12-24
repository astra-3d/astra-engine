// Rings that raindrops leave on water, seen from above.
//= size 0.3
//= strength 0.5

// Three numbers from 0 to 1 for a drop.
fn drop(cell: vec2f, round: f32) -> vec3f {
    let a = fract(vec3f(cell.xyx + round * 7.31) * vec3f(0.1031, 0.1030, 0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.xxy + b.yzz) * b.zyx);
}

fn raindrops(at: Pixel, size: f32, strength: f32) -> vec3f {
    let place = at.world.xz / size;
    var lean = vec2f();
    // Drops of the cells around it reach into this one.
    for (var i = 0; i < 9; i++) {
        let cell = floor(place) + vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
        let time = at.time * 0.9 + drop(cell, 0.0).z;
        let own = drop(cell, floor(time));
        let age = fract(time);
        let way = place - cell - own.xy;
        let far = length(way);
        let ring = far - age * 1.1;
        let high = sin(ring * 40.0) * smoothstep(0.16, 0.0, abs(ring)) * (1.0 - age);
        lean += way / max(far, 0.001) * high;
    }
    // From far away, a pixel has many rings.
    let near = saturate(1.0 - at.far * 0.04);
    return normalize(at.normal + vec3f(lean.x, 0.0, lean.y) * strength * near);
}

// Draws the sky where there is nothing else, and haze over everything else.

@group(1) @binding(0) var depths: texture_depth_2d;

struct VertexOut {
    @invariant @builtin(position) position: vec4f,
    @location(0) place: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOut {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    var out: VertexOut;
    // As far away as nothing, so that the depth test tells sky from things.
    out.position = vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
    out.place = corner;
    return out;
}

@fragment
fn sky(in: VertexOut) -> @location(0) vec4f {
    let direction = normalize(ray_through(in.place));
    // Sampled in every case, because it finds the right size of the picture by itself.
    let behind = textureSample(skybox, smooth_sampler, air.turn * direction).rgb * air.skybox_brightness;
    if air.skybox == 2u {
        return vec4f(behind, 1.0);
    }
    var light = sky_light(direction);
    if to_ground(air.height, direction.y) < 0.0 {
        if air.skybox == 1u {
            light += behind * through_all(air.height, direction.y);
        }
        // The straight line is exact where a cosine is not.
        let away = length(direction - air.to_sun);
        let disc = 1.0 - smoothstep(SUN_RADIUS * 0.95, SUN_RADIUS * 1.05, away);
        // The real one is 40 times brighter than this, which no screen can show.
        light += disc * 300.0 * air.sun * sun_at(air.height, direction.y);
    }
    return vec4f(light, 1.0);
}

@fragment
fn haze(in: VertexOut) -> @location(0) vec4f {
    let depth = textureLoad(depths, vec2i(in.position.xy), 0);
    let way = ray_through(in.place);
    // Depth goes by the distance along the middle of the picture.
    return haze_before(in.place, way, air.near / depth * length(way));
}

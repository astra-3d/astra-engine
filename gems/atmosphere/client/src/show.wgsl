// Draws the sky where there is nothing else, and haze over everything else.

@group(0) @binding(4) var sky_picture: texture_2d<f32>;
@group(0) @binding(5) var haze_volume: texture_3d<f32>;
@group(0) @binding(6) var depths: texture_depth_2d;
@group(0) @binding(7) var skybox: texture_cube<f32>;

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
    var light = textureSampleLevel(sky_picture, smooth_sampler, sky_place(direction), 0.0).rgb;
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
    // Depth goes by the distance along the middle of the picture.
    let away = air.near / depth * length(ray_through(in.place)) * 0.001;
    let slice = sqrt(min(away / FAR, 1.0)) * SLICES;
    let found = textureSampleLevel(haze_volume, smooth_sampler, vec3f(in.place, (slice - 0.5) / SLICES), 0.0);
    // Within the first slice there is less of it the closer things are.
    let part = min(slice * slice, 1.0);
    if air.skybox == 2u {
        // Air takes the colour of the picture close to the horizon, without its details.
        let way = ray_through(in.place);
        let level = air.turn * vec3f(way.x, max(way.y, 0.1 * length(way)), way.z);
        let light = textureSampleLevel(skybox, smooth_sampler, level, 5.0).rgb * air.skybox_brightness;
        return vec4f(light * (1.0 - found.a) * part, 1.0 - (1.0 - found.a) * part);
    }
    return vec4f(found.rgb * part, 1.0 - (1.0 - found.a) * part);
}

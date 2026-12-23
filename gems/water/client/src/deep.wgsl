// The light that water sends to an eye in it. Needs `through.wgsl`.
//
// Light from above gets less with the depth by one power, and on its way to the eye by another.
// So all that comes along a way is a formula. There are two kinds: light of the sun that was
// turned aside once, mostly by a little, and light that was turned aside often and comes from
// everywhere, but more from above.

// What a metre of water takes from what one sees through it.
fn water_takes() -> vec3f {
    return water.absorb + water.scatter;
}

// What a metre of depth takes from the light from above. Most light that is turned aside goes on
// downwards.
fn depth_takes() -> vec3f {
    return water.absorb * 1.15 + water.scatter * 0.06;
}

// What a metre of depth takes from the beams of the sun. Light that is turned aside by very
// little stays in them.
fn beam_takes() -> vec3f {
    return (water.absorb + water.scatter * 0.4) / sun_in_water().y;
}

// The beams of the sun right under the surface.
fn beam(reached: f32) -> vec3f {
    let up = max(view.sun_direction.y, 0.0);
    return view.sun_color * (reached * up * (1.0 - mirrored(up)) / sun_in_water().y);
}

fn turned_aside(cosine: f32, narrow: f32) -> f32 {
    let square = narrow * narrow;
    let rest = 1.0 + square - 2.0 * narrow * cosine;
    return (1.0 - square) / (rest * sqrt(rest));
}

// How much light goes on in a direction, for the cosine to its old one. 1 on average.
fn phase(cosine: f32) -> f32 {
    return 0.42 * turned_aside(cosine, 0.76) + 0.58 * turned_aside(cosine, 0.25);
}

// The sum over a way of light that gets less with the depth.
fn along(takes: vec3f, direction: vec3f, depth: f32, long: f32) -> vec3f {
    let rate = water_takes() - takes * direction.y;
    let all = rate * long;
    let few = abs(all) < vec3f(1e-3);
    let sum = select((1.0 - exp(-clamp(all, vec3f(-30.0), vec3f(60.0)))) / select(rate, vec3f(1.0), few), vec3f(long), few);
    return sum * exp(-takes * depth);
}

// The light along a way of this length to an eye `depth` metres down. `reached` is the part of
// the sun that gets through the clouds.
fn light_along(direction: vec3f, depth: f32, long: f32, reached: f32) -> vec3f {
    let sun = beam(reached);
    let once = sun * phase(dot(direction, sun_in_water())) * along(beam_takes(), direction, depth, long);
    let around = sun * sun_in_water().y + view.ambient * 0.93;
    let up = direction.y;
    let often = around * (0.62 + 0.38 * up + 0.25 * up * up) * along(depth_takes(), direction, depth, long);
    return water.glow * water_takes() * (0.5 * once + often);
}

// The light on something that is this deep, compared with how it was drawn, dry. `bright` is
// what waves make of the sun there.
fn light_at(depth: f32, reached: f32, bright: f32) -> vec3f {
    let up = max(view.sun_direction.y, 0.0);
    let dry = view.sun_color * reached * up;
    let sun = beam(reached) * sun_in_water().y;
    let deep = max(depth, 0.0);
    return (sun * bright * exp(-beam_takes() * deep) + (sun * 0.12 + view.ambient * 0.93) * exp(-depth_takes() * deep))
        / max(dry + view.ambient, vec3f(1e-5));
}

// What a pixel shows of the water of `wash.wgsl`. Needs `surf_look.wgsl` and `wash_seen.wgsl`.

// The seconds after which a pattern on the water begins again. As in `wash.rs`.
const WASH_TURN = 3.2;

struct Flown {
    surf: Surf,
    velocity: vec2f,
    // Where in the picture of foam each of two patterns is, and the part of the first one.
    strands: vec4f,
    part: f32,
}

fn wash_look(place: vec2f) -> Flown {
    let seen = wash_smooth(wash_surface, wave_sampler, place);
    let bends = wash_smooth(wash_bends, wave_sampler, place);
    let foam = textureSampleLevel(wash_foam, wave_sampler, place / WASH_SIZE, 0.0);
    let drift = textureSampleLevel(wash_drift, wave_sampler, place / WASH_SIZE, 0.0);
    var out: Flown;
    out.surf = NO_SURF;
    out.surf.slope = clamp(bends.xy, vec2f(-2.5), vec2f(2.5));
    out.surf.fresh = foam.x;
    out.surf.left = foam.y;
    out.surf.air = foam.z;
    out.surf.film = seen.y;
    out.surf.wet = saturate(bends.w);
    out.surf.sheet = 1.0 - smoothstep(0.05, 0.4, seen.y);
    // What the ebb leaves on the sand.
    out.surf.line = 0.5 * foam.y;
    out.surf.is_near = true;
    out.velocity = seen.zw;
    let turn = water.time / WASH_TURN;
    let other = vec2f(12.16, 4.48);
    out.strands = place.xyxy - drift
        + vec4f(floor(turn) * other, floor(turn + 0.5) * other + vec2f(61.0, 23.0));
    out.part = 1.0 - abs(2.0 * fract(turn) - 1.0);
    return out;
}

fn mix_surf(a: Surf, b: Surf, part: f32) -> Surf {
    return Surf(
        mix(a.slope, b.slope, part),
        mix(a.fresh, b.fresh, part),
        mix(a.left, b.left, part),
        mix(a.air, b.air, part),
        a.from_place * (1.0 - part),
        mix(a.line, b.line, part),
        mix(a.film, b.film, part),
        mix(a.wet, b.wet, part),
        mix(a.sheet, b.sheet, part),
        a.impact * (1.0 - part),
        a.is_near || b.is_near,
    );
}

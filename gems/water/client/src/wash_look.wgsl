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

// For a place in the sector of the camera. `fine` is from `wash_fine`.
fn wash_look(place: vec2f, fine: f32) -> Flown {
    var seen = vec4f(0.0);
    var bends = vec4f(0.0);
    var foam = vec4f(0.0);
    var drift = vec4f(0.0);
    let layers = wash_layers(fine);
    for (var layer = layers.x; layer <= layers.y; layer++) {
        let part = wash_layer(layer, fine);
        seen += part.x * wash_smooth(wash_surface, wave_sampler, place, part.y, layer);
        bends += part.x * wash_smooth(wash_bends, wave_sampler, place, part.y, layer);
        foam += part.x * textureSampleLevel(wash_foam, wave_sampler, place / part.y, layer, 0.0);
        // Half of one way and half of another would be a third pattern.
        if part.x >= 0.5 {
            drift = textureSampleLevel(wash_drift, wave_sampler, place / part.y, layer, 0.0);
        }
    }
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

// From the formula to water that flows. Half of the foam of both would be less than either has, so
// the one stays until the other is there.
fn mix_surf(a: Surf, b: Surf, part: f32) -> Surf {
    let stays = 1.0 - smoothstep(0.4, 1.0, part);
    let comes = smoothstep(0.0, 0.6, part);
    return Surf(
        mix(a.slope, b.slope, part),
        max(a.fresh * stays, b.fresh * comes),
        max(a.left * stays, b.left * comes),
        max(a.air * stays, b.air * comes),
        a.from_place * (1.0 - part),
        mix(a.line, b.line, part),
        mix(a.film, b.film, part),
        mix(a.wet, b.wet, part),
        mix(a.sheet, b.sheet, part),
        a.impact * (1.0 - part),
        a.is_near || b.is_near,
    );
}

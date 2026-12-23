// The points of lakes and rivers. They stay where they are, so the vertex shader moves them.
// Needs `moved.wgsl` and `water.wgsl`.

struct BodyPoint {
    // Without waves, from the middle of the sector of its water.
    @location(0) place: vec3f,
    // The depth, what waves feel of it, the longest wave, and how far apart points are.
    @location(1) water: vec4f,
    // The current, how white the water is, and how much of a river is left.
    @location(2) flow: vec4f,
    // How the water at rest goes up along x and z.
    @location(3) slope: vec2f,
    // The middle of the sector, relative to the camera.
    @location(4) middle: vec3f,
}

@vertex
fn body_vertex(in: BodyPoint) -> VertexOut {
    let place = in.middle + in.place;
    let rest = place.xz;
    let away = length(place);
    let ahead = normalize(rest + vec2f(1e-6, 0.0));
    let least = max(max(min(away / 54.0, away * sqrt(away) / water.root), 0.5), in.water.w) * 2.0;
    let foot = footprint(away, max(abs(place.y) / away, 0.04));
    let moved = move_by_waves(Still(rest, least, foot, ahead, 0.0, in.water.y, in.water.z, vec2f(0.0)));
    var out: VertexOut;
    let height = max(moved.height, -0.9 * in.water.y);
    // As far away as this, the world is round for the sea too.
    let round_away = max(length(rest) - FLAT, 0.0);
    out.place = vec3f(
        rest.x + moved.aside.x,
        place.y + height - round_away * round_away / (2.0 * EARTH),
        rest.y + moved.aside.y,
    );
    out.position = view.view_projection * vec4f(out.place, 1.0);
    out.rest = rest;
    out.slope = slope_of(moved) + in.slope;
    let shown = moved.shown + textureLoad(ripple_slopes, vec2i(0), 8).zw
        + textureLoad(fine_slopes, vec2i(0), 8).zw;
    out.shown = vec3f(shown, height);
    // Water with small waves only breaks less often.
    let scale = water.foam_scale;
    let kept = held(0.52, in.water.y, in.water.z);
    out.push = vec4f(moved.push.xy * scale, max(1.0 - moved.push.zw * scale * scale, vec2f(0.0)) * kept * kept);
    out.shore = vec4f(in.water.x, 0.0, 0.0, 0.0);
    out.flow = in.flow;
    out.reach = in.water.z;
    out.time = 0.0;
    out.traits_0 = vec4f(0.0);
    out.traits_1 = vec4f(0.0);
    out.traits_2 = vec4f(0.0);
    out.traits_3 = vec4f(0.0);
    out.remains = vec3f(1.0, 1.0, 0.0);
    out.day = daylight(out.place);
    return out;
}

// The surface of the water, seen by an eye in it. Needs `water.wgsl` and `deep.wgsl`.

// How much light water bends: red a little less than blue, so the edge of the window has colours.
const BENDS = vec3f(1.3305, 1.3345, 1.3405);

// The ground that the surface mirrors, where the picture does not show it: sand.
const SAND = vec3f(0.42, 0.40, 0.37);

// The water from below: a round window to the sky, and around it a mirror of the depths.
@fragment
fn from_below(in: VertexOut) -> @location(0) vec4f {
    // Where the beach is dry, the grid dives into the ground. An eye over the water would see the
    // back of that, as thin water is drawn a little before the ground.
    if !IS_BODY && in.shore.x < 0.0 && water.level < 0.0 {
        discard;
    }
    let away = length(in.place);
    let to_eye = -in.place / away;
    let sun = view.sun_direction;
    let ahead = normalize(in.place.xz + vec2f(1e-6, 0.0));
    let across = across_of(ahead);
    let foot = footprint(away, abs(to_eye.y));
    let side = across_of(water.wind);
    let far = select(1.0 - near_part(away), 1.0, IS_BODY);
    var slope = in.slope;
    var turned = water.rough - in.shown.xy - water.short_rough;
    let on_water = in.rest + water.corner;
    if far > 0.0 {
        let short = textureSampleGrad(short_slopes, wave_sampler, on_water / 1024.0 + 0.5, ahead * foot.x / 1024.0, across * foot.y / 1024.0);
        let left = far * held(0.52, max(in.shore.x, 0.0), in.reach);
        slope += (water.wind * short.x + side * short.y) * left;
        turned += max(short.zw - short.xy * short.xy, vec2f(0.0)) * left * left;
    }
    // As from above: from the side, short ripples are roughness. They would be single bright dots
    // far outside the window.
    let wide = max(foot, vec2f(1.4 * BLURRED * (1.0 - smoothstep(0.0, 1.0, abs(to_eye.y)))));
    let ripples = slopes_at(ripple_slopes, on_water / 32.0, ahead * wide.x / 32.0, across * wide.y / 32.0);
    slope += water.wind * ripples.x + side * ripples.y;
    turned += max(ripples.zw - ripples.xy * ripples.xy, vec2f(0.0));
    let fine_clear = repeats(4.0, away);
    var fine = vec4f(0.0, 0.0, textureLoad(fine_slopes, vec2i(0), 8).zw);
    if fine_clear > 0.0 {
        fine = slopes_at(fine_slopes, on_water / 4.0, ahead * wide.x / 4.0, across * wide.y / 4.0);
    }
    slope += (water.wind * fine.x + side * fine.y) * fine_clear;
    turned += max(fine.zw - fine.xy * fine.xy * fine_clear * fine_clear, vec2f(0.0));
    turned = max(turned, vec2f(LEAST_ROUGH * 0.2));
    // Closer than this, the smallest waves of the picture are wider than a pixel. An edge that
    // is sharp looks more like water than one that is blurred by waves that nobody sees.
    let rough = 0.5 * (turned.x + turned.y) * mix(0.12, 1.0, saturate(wide.x / 0.04));
    let reached = sun_reaches(shade_map, shade_sampler, view.shade, sun, in.place);

    // The window to the sky ends where light is bent so much that none gets out. Slopes that
    // the pixel cannot show make its edge soft.
    let normal = normalize(vec3f(slope.x, -1.0, slope.y));
    let cosine = max(dot(normal, to_eye), 0.0);
    let sine = sqrt(1.0 - cosine * cosine);
    let soft = max(sqrt(rough) * sine, max(fwidth(cosine), 0.004));
    let last = sqrt(1.0 - 1.0 / (BENDS * BENDS));
    let open = smoothstep(vec3f(-1.0), vec3f(1.0), (cosine - last) / soft);
    let level_part = -to_eye - normal * dot(-to_eye, normal);
    // Close to the edge, a pixel sees a wide part of the sky.
    let steep = sqrt(max(1.0 - WATER_BENDS * WATER_BENDS * sine * sine, 0.3 * soft));
    var out = normalize(WATER_BENDS * level_part - normal * steep);
    out = normalize(vec3f(out.x, abs(out.y) + 1e-3, out.z));
    let window = open * (1.0 - mirrored(steep));
    let spread = min(2.0 * sqrt(rough) * WATER_BENDS / max(steep, 0.15) * 0.4 + 0.5 * soft / max(steep, 0.1), 0.5);
    var sky = sky_light_from(in.place, out, view.ambient, spread);

    // Land and things over the water: where the picture shows what lies far away in this direction.
    if water.see > 0.0 {
        let clip = view.view_projection * vec4f(in.place + out * 400.0, 1.0);
        if clip.w > 0.0 {
            let at = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
            let inside = min(at, 1.0 - at);
            let shown = smoothstep(0.0, 0.04, min(inside.x, inside.y));
            if shown > 0.0 {
                let size = vec2f(water.pixels_x, water.pixels_y);
                let texel = vec2u(at * size);
                let there = textureLoad(behind_depth, texel, 0);
                if there > 0.0 {
                    let found = place_behind(at * size, there);
                    let over = smoothstep(0.0, 0.3, found.y - in.place.y);
                    sky = mix(sky, textureLoad(behind_color, texel, 0).rgb, shown * over);
                }
            }
        }
    }

    // What it mirrors is the water farther down, in the light that is there, and the ground.
    var back = reflect(-to_eye, normal);
    back = normalize(vec3f(back.x, -max(abs(back.y), 0.02), back.z));
    let deep = max(in.shore.x, 0.05);
    let long = min(deep / -back.y, 400.0);
    var mirror = light_along(back, 0.0, long, reached);
    if deep < 40.0 {
        let ground = in.place + back * long;
        let bright = caustic(ground.xz, deep, 0.05 * long + 0.05);
        var color = SAND * (view.sun_color * reached * max(sun.y, 0.0) + view.ambient);
        let clip = view.view_projection * vec4f(ground, 1.0);
        let at = clip.xy / max(clip.w, 0.01) * vec2f(0.5, -0.5) + 0.5;
        let inside = min(at, 1.0 - at);
        if clip.w > 0.1 && min(inside.x, inside.y) > 0.0 {
            let size = vec2f(water.pixels_x, water.pixels_y);
            let there = textureLoad(behind_depth, vec2u(at * size), 0);
            let found = place_behind(at * size, max(there, 1e-9));
            // Only if the picture shows the ground there, and nothing before it.
            let same = 1.0 - smoothstep(0.5, 2.0, distance(found, ground) / (0.5 + 0.1 * long));
            color = mix(color, textureLoad(behind_color, vec2u(at * size), 0).rgb, same * smoothstep(0.0, 0.1, min(inside.x, inside.y)));
        }
        mirror += color * light_at(deep, reached, bright) * exp(-water_takes() * long);
    }
    var light = mix(mirror, sky, window);

    // The sun, spread by all slopes of the pixel.
    if sun.y > 0.0 {
        let half_way = normalize(-(WATER_BENDS * to_eye + sun));
        if half_way.y < -0.05 {
            let wanted = half_way.xz / -half_way.y - slope;
            // The sun is as wide as this many slopes.
            let wide = rough + 0.0004;
            let many = exp(-0.5 * dot(wanted, wanted) / wide) / (TURN * wide);
            let up = -half_way.y;
            let bent = abs(WATER_BENDS * dot(to_eye, half_way) + dot(sun, half_way));
            let through = abs(dot(sun, half_way) * dot(to_eye, half_way)) / max(abs(to_eye.y) * bent * bent, 1e-3);
            let glow = PI * (1.0 - mirrored(abs(dot(sun, half_way)))) * many * through / (up * up * up * up);
            light += view.sun_color * reached * min(glow, 60.0);
        }
    }

    // Foam lies on the water and is lit from above. The bubbles that hang under it blur it, so from
    // below it is a bright cloud without edges. That is a broad version of the picture of foam.
    let patches = foam_at(on_water / 128.0, ahead * foot.x / 128.0, across * foot.y / 128.0);
    let ragged = (patches.x - 0.5) * sqrt(12.0 * RAGGED);
    let hidden_push = sqrt(max(in.push.zw, vec2f(0.0)) + RAGGED * patches.y + SOFT);
    var chance = max(1.0 / (1.0 + exp(-1.7 * (in.push.xy + ragged - water.foam_limit) / hidden_push)) - LEAST_FOAM, vec2f(0.0));
    if IS_BODY {
        chance = max(chance, vec2f(in.flow.z * 0.8, in.flow.z));
    }
    if max(chance.x, chance.y) > 0.0 {
        let cloud = max(foot, vec2f(0.55));
        let puffs = max(foot, vec2f(0.16));
        let shift = slope * 0.35;
        let broad = foam_at((on_water + shift) / 8.0, ahead * cloud.x / 8.0, across * cloud.y / 8.0);
        let fine_one = foam_at((on_water + shift) / 9.14285714, ahead * puffs.x / 9.14285714, across * puffs.y / 9.14285714);
        let thin = min(chance.y * 0.9, 0.5);
        let white = saturate(max(covered(chance.x, broad.xy) * 0.85, covered(thin, broad.xy) * 0.5));
        let bubbles = 0.3 * smoothstep(0.0, 0.7, max(chance.x, chance.y));
        // Thick foam lets less light through than thin foam.
        let thick = 0.72 - 0.3 * white + 0.5 * (0.5 - fine_one.x);
        let sent = water.foam * vec3f(0.80, 1.0, 1.06) * thick;
        let lit = sent * (view.sun_color * reached * max(sun.y, 0.0) + view.ambient);
        light = mix(light, lit, max(white, bubbles) * (0.75 + 0.25 * fine_one.x));
    }
    // Only rivers and lakes use the fourth component for opacity.
    return vec4f(light, select(1.0, in.flow.w, IS_BODY));
}

// Moves the points of the grid with the waves. Every point is computed once here, and not each
// time that a triangle needs it. Needs `moved.wgsl`, `surf.wgsl`, `bed.wgsl` and
// `wash_seen.wgsl`.

@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var<storage, read> waves: array<Wave>;
@group(0) @binding(2) var<storage, read> squares: array<Square>;
@group(0) @binding(3) var<storage, read_write> points: array<Point>;
@group(0) @binding(4) var<storage, read> bottom: Bottom;
@group(0) @binding(5) var bed: texture_2d_array<u32>;
@group(0) @binding(6) var<storage, read_write> spray: Impacts;
@group(0) @binding(7) var wash_surface: texture_2d_array<f32>;
@group(0) @binding(8) var wash_bends: texture_2d_array<f32>;
@group(0) @binding(9) var wash_sampler: sampler;

struct Impact {
    origin: vec3f,
    since: f32,
    towards: vec2f,
    power: u32,
    seed: u32,
}

struct Impacts {
    vertices: u32,
    count: atomic<u32>,
    first: vec2u,
    list: array<Impact>,
}

// Only the first part of the rush up the beach throws water into the air.
// The right and bottom rows belong to the next square. Within 30 m there are points every half
// metre at least. Where there are more, only every second one counts.
fn impact(index: u32, spacing: f32, rest: vec2f, away: f32, coast: Coast, last: f32, fronts: ptr<function, array<Front, FRONTS>>) {
    if water.spray <= 0.0 || away >= 30.0 || coast.depth >= 0.12
        || index % SIDE == SIDE - 1u || index / SIDE == SIDE - 1u
        || (spacing < 0.4 && ((index % SIDE) | (index / SIDE)) % 2u == 1u) {
        return;
    }
    let ground = -coast.depth;
    for (var i = 0; i < FRONTS - 1; i++) {
        let front = fronts[i];
        let rush = min(front.climbs, 0.55);
        if rush <= 0.06 || ground >= 0.78 * rush {
            continue;
        }
        // Just below sea level the foot still follows the travel time of the wave.
        let reach = max(front.climbs, front.height);
        let since = select(wash_times(front, ground).x, front.age + LEAD, ground < 0.0)
            - 0.22 * (1.0 - smoothstep(0.0, 0.5, ground / front.climbs));
        if since < 0.0 || since > 0.8 {
            continue;
        }
        // Keep the momentum of the incoming sheet. Only a small part of the
        // opposing flow can lift droplets off the sloping sand.
        let incoming = wash_velocity(front, max(front.landed - since, 0.0));
        let backwash = opposing(front, fronts[i + 1]);
        let closing = max(0.0, incoming) + backwash;
        let flux = reach * closing * closing;
        let wave = u32(last + 801.0 - f32(i)) % 400u;
        let phase = chance_of(wave, 5u);
        let at = (rest + water.corner) * (TURN / 1024.0);
        // Adjacent sites share a breaking front. Both wavelengths wrap exactly
        // across sector edges, including when the camera changes sector.
        let cluster = 0.5 + 0.32 * sine(at, 137.0, 93.0, phase)
            + 0.23 * sine(at, -221.0, 159.0, phase * 3.0);
        let burst = smoothstep(0.08, 0.82, cluster + 0.08 * smoothstep(0.6, 3.0, flux));
        let force = front.broken * smoothstep(0.06, 0.18, reach)
            * smoothstep(-0.12, 0.0, ground) * (1.0 - smoothstep(0.12, 0.78, ground / rush))
            * burst * (0.82 + 0.36 * smoothstep(0.04, 1.1, flux));
        // Launch speed in m/s, measured along the beach and above its tangent.
        // A gently sloping beach dissipates most of the impact in surface foam.
        let along = clamp(0.55 * sqrt(9.81 * reach) + 0.45 * incoming, 0.0, 3.6);
        let up = min(0.35 * along + 0.12 * backwash, 1.35) * (0.68 + 0.32 * burst);
        // A short train of drops leaves over 0.38 s. Nothing remains aloft
        // beyond the flight of the fastest drop, even when rounding to unorm.
        if force <= 0.025 || since > 0.39 + 2.0 * 1.42 * up / 9.81 {
            continue;
        }
        // Reconstruct the actual film at this instant instead of starting the
        // drops at the peak of a later, higher wave.
        let speed = surf_speed(coast.depth);
        let height = lift_of(front, speed, (front.age - since) * speed).x;
        var start = front;
        start.landed -= since;
        let film = sheet_of(start, climbed(start) - ground);
        let surface = max(ground + film, height);
        if surface <= ground + 0.002 {
            continue;
        }
        let origin = vec3f(rest.x, water.level + surface, rest.y);
        let cell = vec2u(vec2i(round((rest + water.corner) * 2.0))) & vec2u(2047u);
        let seed = (wave << 22u) | (cell.x << 11u) | cell.y;
        let weight = min(1.0, 1.15 * sqrt(force)) * (1.0 - smoothstep(16.0, 30.0, away));
        let slot = atomicAdd(&spray.count, 1u);
        let power = pack4x8unorm(vec4f(along * 0.25, up * 0.2, weight, coast.grade * 4.0));
        spray.list[slot] = Impact(origin, since, normalize(coast.towards), power, seed);
        return;
    }
}

@compute @workgroup_size(64)
fn move_points(@builtin(global_invocation_id) id: vec3u) {
    let square_index = id.x / (SIDE * SIDE);
    let index = id.x % (SIDE * SIDE);
    if square_index >= water.square_count {
        return;
    }
    let rest = at_rest(squares[square_index], index);

    // A wave needs at least two points. It goes by the distance and not by the level, so that
    // nothing jumps.
    let away = length(vec3f(rest.x, water.level, rest.y));
    let least = max(min(away / 54.0, away * sqrt(away) / water.root), 0.5) * 2.0;
    let ahead = normalize(rest + vec2f(1e-6, 0.0));
    let foot = footprint(away, max(abs(water.level) / away, 0.04));
    let near = near_part(away);
    let ground = ground_at(rest);
    let moved = move_by_waves(Still(rest, least, foot, ahead, near, ground.calm, 1e6, ground.slope));
    // No trough goes down to the ground.
    let sea = max(moved.height, -0.9 * ground.calm);
    var fitted = 0.0;
    var height = sea;
    var aside = moved.aside;
    var slope = slope_of(moved);
    var coast = Coast(ground.depth, 0.0, vec2f(0.0), 0.0);
    var traits: array<vec2u, 4>;
    var remains = vec3f(1.0, 1.0, 0.0);
    var discharge = vec2f(0.0);
    var thickness = 0.0;
    let flowing = wash_part(rest);
    if ground.is_near {
        let beach = beach_at(rest);
        let is_coast = has_surf(beach.coast);
        if is_coast {
            coast = beach.coast;
            fitted = beach.fitted;
        }
        // Nothing of the formula is seen where all is water that flows, and it costs the most.
        if is_coast && !is_all_wash(rest) {
            let apart = 0.5 * least;
            let last = last_wave(coast);
            let shoal = shoal_at(coast);
            var fronts: array<Front, FRONTS>;
            for (var i = 0; i < FRONTS; i++) {
                let number = last + 1.0 - f32(i);
                let here = traits_of(bends_of(rest + water.corner, number, coast.depth), shoal, apart);
                fronts[i] = front_of(here, number, shoal.to_go, shoal.speed, shoal.depth, -coast.depth, apart, coast.grade);
                traits[slot_of(number)] = packed_traits(here);
            }
            let lifted = lift(coast, &fronts, height, 0.0);
            // Water that flows knows better where it splashes. See `wash.wgsl`.
            if water.wash_wide <= 0.0 {
                impact(index, squares[square_index].spacing, rest, away, coast, last, &fronts);
            }
            remains = remains_of(coast, &fronts);
            let to_shore = normalize(coast.towards);
            if coast.depth < 0.5 {
                // Increasing depth is downhill. Fall back to the wave direction on flat sand.
                let grade = -dot(beach.slope, to_shore);
                let uphill = normalize(mix(to_shore, -beach.slope / max(length(beach.slope), 1e-5),
                    smoothstep(0.015, 0.06, grade)));
                discharge = to_shore * lifted.currents.x + uphill * lifted.currents.y;
                thickness = lifted.currents.z;
            }
            height = lifted.height;
            aside += to_shore * lifted.aside;
            // Where the pixel resolves the face, avoid two more evaluations
            // of all fronts for a slope that would have zero weight.
            let coarse = 1.0 - close_look(coast.depth);
            if coarse > 0.0 {
                slope += to_shore * surf_slope(coast, &fronts, apart) * coarse;
            }
            slope = mix(slope, -beach.slope, lifted.sheet);
            height = on_ground(coast, &fronts, height);
        }
    }
    if flowing > 0.0 && ground.is_near {
        let place = rest + water.corner;
        let fine = wash_fine(rest);
        // The front of a wave is narrower than the points are apart, and would look like a saw.
        // So a point gets the average of the water around it. Pixels still see the front.
        let wide = mix(0.4, 0.55, smoothstep(25.0, 45.0, away)) * least * smoothstep(2.0, 10.0, away);
        let seen = 0.25 * (wash_at(wash_surface, wash_sampler, place + wide * vec2f(1.0, 0.4), fine)
            + wash_at(wash_surface, wash_sampler, place + wide * vec2f(-0.4, 1.0), fine)
            + wash_at(wash_surface, wash_sampler, place + wide * vec2f(-1.0, -0.4), fine)
            + wash_at(wash_surface, wash_sampler, place + wide * vec2f(0.4, -1.0), fine));
        let bends = wash_at(wash_bends, wash_sampler, place, fine);
        // Where the sand is wet it is drawn as water without any depth. Farther up, points dive.
        let dry = 0.6 * (1.0 - smoothstep(0.004, 0.02, bends.w)) * smoothstep(-0.3, -0.1, -coast.depth);
        let there = seen.x + sea * smoothstep(0.0, 1.5, coast.depth) - dry;
        height = mix(height, there, flowing);
        // Where points are far apart, one that leans would pass the next one.
        let upright = 1.0 - smoothstep(16.0, 34.0, away);
        aside = mix(aside, moved.aside + seen.zw * LEANS * smoothstep(0.1, 0.4, seen.y) * upright, flowing);
        slope = mix(slope, slope_of(moved), flowing);
    }
    let round_away = max(length(rest) - FLAT, 0.0);
    let scale = water.foam_scale;
    points[id.x] = Point(
        vec3f(
            rest.x + aside.x,
            water.level + height - round_away * round_away / (2.0 * EARTH),
            rest.y + aside.y,
        ),
        pack2x16float(slope),
        pack2x16float(moved.shown),
        pack2x16float(vec2f(height, 0.0)) | pack4x8unorm(vec4f(0.0, 0.0, coast.grade * 4.0, fitted)),
        pack2x16float(moved.push.xy * scale),
        pack2x16float(1.0 - moved.push.zw * scale * scale),
        pack2x16float(vec2f(coast.depth, sea)),
        pack2x16snorm(coast.towards),
        coast.time,
        traits,
        pack2x16unorm(remains.xy),
        remains.z,
        pack2x16float(discharge),
        thickness,
    );
}

// Sand stays wet for a while after the water has left it, and that is drawn as water without
// any depth. So the points stay on the ground as far up as waves reach, and dive under it there.
fn on_ground(coast: Coast, fronts: ptr<function, array<Front, FRONTS>>, height: f32) -> f32 {
    let ground = -coast.depth;
    if ground < -0.4 {
        return height;
    }
    var highest = 0.0;
    for (var i = 0; i < FRONTS; i++) {
        highest = max(highest, fronts[i].climbs);
    }
    if ground < highest + 0.05 {
        return max(height, ground);
    }
    return ground - 0.6;
}

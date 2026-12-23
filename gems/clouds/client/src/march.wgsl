// Follows a ray through the clouds. `trace.wgsl` does it for the screen, and `reflect.wgsl` for
// reflections.

@group(1) @binding(7) var lights: texture_3d<f32>;

// What the weather has. A program with all of it would be slower, even for skies without it.
override HAS_VOLUME: bool = true;
override HAS_HEAPS: bool = true;
// Pictures with large pixels need fewer steps far away. This is how much their length grows with
// the distance, beside what they do anyway.
override GROWS: f32 = 0.0;

// As far as rays go, in metres.
const END = 160000.0;
const NOTHING = 1000000.0;

// The two distances in kilometres at which a ray from `height` is `goal` kilometres high. No
// such place if the first is larger.
fn to_height(height: f32, up: f32, goal: f32) -> vec2f {
    let b = (GROUND + height) * up;
    let c = (height - goal) * (2.0 * GROUND + height + goal);
    let root = b * b - c;
    if root < 0.0 {
        return vec2f(1.0, -1.0);
    }
    let r = sqrt(root);
    return vec2f(-b - r, -b + r);
}

fn aside(along: f32, g: f32) -> f32 {
    let a = 1.0 + g * g - 2.0 * g * along;
    return (1.0 - g * g) / (4.0 * PI * a * sqrt(a));
}

// How long steps are in clouds. A dense cloud hides everything after about 100 metres, so few
// of these short steps are needed.
fn step_at(t: f32) -> f32 {
    return max(min(clouds.step * 0.4, clouds.step * 0.12 + t * 0.004), t * 0.004 * (1.0 + t * GROWS));
}

// And in the clear air between them.
fn stride_at(t: f32) -> f32 {
    return max(min(clouds.step * 2.0, clouds.step * 0.5 + t * 0.05), t * (0.01 + 0.015 * clouds.rough));
}

struct Seen {
    light: vec3f,
    through: f32,
}

// What a ray meets, without the air in front of it.
struct Met {
    light: vec3f,
    through: f32,
    // Metres to the front, the middle and the back.
    front: f32,
    away: f32,
    back: f32,
}

// How dense a small heap is at a height from 0 to 1 in its layer. `heap` is from `heap_at`.
fn heap_part(heap: f32, h: f32) -> f32 {
    let top = 0.25 + 0.75 * sqrt(heap);
    let bottom = 0.3 * (1.0 - heap);
    return heap * (0.35 + 0.65 * heap) * 1.5 * smoothstep(0.0, 0.45, top - h) * smoothstep(0.0, 0.2, h - bottom + 0.05);
}

// The high layer. Streaks and veils are a sheet. Small heaps have a height, so rays go through.
fn high_layer(direction: vec3f, limit: f32, sun: vec3f, along: f32, grained: f32) -> vec4f {
    let height = clouds.altitude * 0.001;
    let ways = to_height(height, direction.y, clouds.high_altitude * 0.001);
    let way = select(ways.y, ways.x, ways.x > 0.0) * 1000.0;
    if clouds.high <= 0.0 || ways.x > ways.y || way <= 0.0 || way > min(limit, END) || (direction.y < 0.0 && ways.x <= 0.0) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let place = clouds.origin.xz + direction.xz * way;
    // How steeply the ray meets the layer, which is bent like the ground.
    let climb = sqrt(max(direction.y * direction.y + 2.0 * (clouds.high_altitude - clouds.altitude) * 0.001 / GROUND, 0.0025));
    let wide = way * clouds.pixel * 1.2 / sqrt(climb);
    var light = vec3f(0.0);
    var through = 1.0;
    if clouds.high_heaps < 1.0 {
        let lost = ice_at(place, wide) * clouds.high_dense * (1.0 - clouds.high_heaps);
        through = exp(-lost / max(climb, 0.15));
        // Ice sends most light on nearly straight.
        let once = (0.75 * aside(along, 0.75) + 0.25 / (4.0 * PI)) * exp(-lost * 0.6);
        let often = 0.9 / (4.0 * PI) * (1.0 - exp(-lost * 3.0)) / (1.0 + lost * 0.35);
        light = (sun * (once + often) * 1.5 + clouds.sky * 0.5) * (1.0 - through);
    }
    var full = 0.0;
    if HAS_HEAPS {
        full = heaps_around(place, wide);
    }
    if HAS_HEAPS && full > 0.0 {
        let size = heap_size();
        let thick = size * 0.45;
        let on = bent(place);
        // Near the horizon a ray would cross many heaps. There, a part of it stands for all.
        let across = normalize(direction.xz + vec2f(1e-6, 0.0)) * min(thick * sqrt(1.0 - climb * climb) / climb, size * 1.6);
        let slope = shade_slope(air.to_sun);
        let to_sun = slope * min(1.0, 2.5 / max(length(slope), 1e-3)) * thick;
        let steps = 7;
        let dense = clouds.high_dense * clouds.high_heaps * 2.2;
        let part = dense / (f32(steps) * clamp(climb, 0.35, 1.0));
        let bright = 0.45 * aside(along, 0.55) + 0.55 * aside(along, -0.1);
        let wider = mix(aside(along, 0.2), 1.0 / (4.0 * PI), 0.5);
        for (var i = 0; i < steps; i++) {
            let s = (f32(i) + grained) / f32(steps);
            let h = select(1.0 - s, s, direction.y >= 0.0);
            let at = on + across * (s - 0.5);
            let found = heap_part(heap_at(at, full, wide, true), h);
            if found <= 0.002 {
                continue;
            }
            var shaded = 0.0;
            for (var k = 0; k < 3; k++) {
                let far = array(0.12, 0.35, 0.8)[k];
                shaded += heap_part(heap_at(at + to_sun * far, full, wide, false), min(h + far, 0.95)) * array(0.3, 0.4, 0.55)[k];
            }
            shaded *= dense * 2.6;
            let once = bright * exp(-shaded);
            let often = wider * (0.9 * exp(-shaded * 0.5) + 0.2 / (1.0 + shaded * 0.4));
            let after = exp(-found * part);
            light += (sun * (once + often) * mix(1.1, 1.4, saturate(air.to_sun.y * 3.0)) + mix(clouds.sky, vec3f(dot(clouds.sky, vec3f(0.33))), 0.5) * mix(0.8, 1.2, h)) * through * (1.0 - after);
            through *= after;
        }
    }
    let faded = 1.0 - smoothstep(60000.0, END, way);
    return vec4f(light * faded, 1.0 - (1.0 - through) * faded);
}

// How much cloud there is between a place and the sun, and straight above it. `base` is where
// its light comes out at the bottom, relative to the camera.
fn light_before(base: vec2f, layer: f32) -> vec2f {
    let level = shade_level(length(base), clouds.spread);
    let fine = floor(level);
    let way = base - air.shade.center;
    let found = textureSampleLevel(lights, smooth_sampler, vec3f(shade_place(way, clouds.spread, fine), layer), 0.0).rg;
    if level == fine {
        return found;
    }
    let next = textureSampleLevel(lights, smooth_sampler, vec3f(shade_place(way, clouds.spread, fine + 1.0), layer), 0.0).rg;
    return mix(found, next, level - fine);
}

// `limit` is where something solid ends the ray, in metres, and `grained` the place within each
// step that is looked at, from 0 to 1.
fn meet(direction: vec3f, limit: f32, grained: f32) -> Met {
    let height = clouds.altitude * 0.001;
    let low = to_height(height, direction.y, clouds.bottom * 0.001) * 1000.0;
    let high = to_height(height, direction.y, (clouds.bottom + clouds.thick) * 0.001) * 1000.0;
    var start = 0.0;
    var end = -1.0;
    // An eye under the ground is there for a mirror. Its rays count from the water, or steps
    // would be too long for clouds overhead.
    var mirror = 0.0;
    if clouds.altitude < 0.0 {
        mirror = to_height(height, direction.y, 0.0).y * 1000.0;
    }
    if clouds.altitude < clouds.bottom {
        start = low.y;
        end = high.y;
        // The ground is in the way.
        if to_ground(height, direction.y) >= 0.0 {
            end = -1.0;
        }
    } else if clouds.altitude <= clouds.bottom + clouds.thick {
        end = select(high.y, low.x, low.x <= low.y && low.x > 0.0);
    } else if high.x <= high.y && high.x > 0.0 {
        start = high.x;
        end = select(high.y, low.x, low.x <= low.y && low.x > 0.0);
    }
    end = min(end, min(limit, END));

    let along = dot(direction, air.to_sun);
    let round = vec3f(
        mix(aside(along, -0.15), aside(along, 0.80), 0.65),
        mix(aside(along, -0.08), aside(along, 0.40), 0.65),
        mix(aside(along, -0.04), aside(along, 0.20), 0.65),
    );
    // How closed the clouds are for a ray that runs along them. It passes many of them one after
    // another, so it finds a gap much more seldom than one that looks up.
    let gaps = 1.0 - air.overcast;
    let closed = 1.0 - gaps * gaps * gaps * gaps;
    var seen = Seen(vec3f(0.0), 1.0);
    var middle = 0.0;
    var weight = 0.0;
    var front = NOTHING;
    var back = 0.0;
    var sun = vec3f(0.0);
    if HAS_VOLUME && end > start {
        // The colour of the sun changes with the height, but little within one layer.
        let at_height = (clouds.bottom + clouds.thick * 0.5) * 0.001;
        sun = air.sun * sun_at(at_height, sun_after(direction, start * 0.001));
        let slope = shade_slope(air.to_sun);
        let to_sun = vec3f(slope.x, 1.0, slope.y) / sqrt(1.0 + dot(slope, slope));
        // Where the next step starts. What it finds is at some place within it, or long steps
        // would see all clouds too late.
        var from_here = start;
        var is_near = false;
        // Steps are short at first, or rays would miss thin clouds in some frames. A flat layer
        // has none of those.
        let first = mix(clouds.rough, 1.0, smoothstep(0.15, 0.4, clouds.kind));
        // What the last step has lost per metre.
        var lost_before = 0.0;
        // Where the search for the edge ends.
        var search = 0.0;
        for (var i = 0u; i < clouds.steps; i++) {
            // The step grows with what is hidden already: what is deep in a cloud hardly counts.
            let hidden = 1.0 - seen.through;
            let fine = step_at(from_here - mirror) * mix(first, clouds.rough, saturate(hidden * 3.0)) * (1.0 + 3.0 * hidden);
            if from_here >= end || seen.through < 0.02 {
                break;
            }
            let stride = select(stride_at(from_here - mirror), fine, is_near);
            // Of a dense step one sees mostly the front, so most places are there.
            let hides = lost_before * stride;
            var part = grained;
            if hides > 0.05 {
                part = -log(1.0 - grained * (1.0 - exp(-hides))) / hides;
            }
            let t = from_here + part * stride;
            let way = direction * t;
            let above = height_after(height, direction.y, t * 0.001) * 1000.0;
            let h = saturate((above - clouds.bottom) / clouds.thick);
            let wide = max(t * clouds.pixel * 1.3, fine / clouds.rough * 0.3);
            let weather = weather_at(way.xz, wide);
            var dense = 0.0;
            if weather.x > 0.0 {
                dense = body(way, h, weather, wide);
            }
            // So little is always eaten.
            if dense <= 0.03 {
                lost_before = 0.0;
                is_near = is_near && t < search;
                // Without any weather, the next cloud is not close.
                from_here += stride * select(1.0, 2.5, weather.x <= 0.0 && !is_near);
                continue;
            }
            if !is_near {
                // The edge is somewhere since the last place.
                is_near = true;
                search = t + fine;
                from_here = max(start, from_here - stride * (1.0 - grained));
                continue;
            }
            search = max(search, t + stride_at(t - mirror) * 0.25);
            dense = carve(dense, way, h, weather.y, wide, t);
            if dense <= 0.0 {
                // The further from a cloud, the longer the step.
                from_here += fine * (1.0 + min(-dense * 12.0, 3.0));
                lost_before = 0.0;
                continue;
            }
            let lost = loss(dense, h, weather.z);
            lost_before = lost;
            // Large parts come from the volume, and small ones from two places close by.
            let base = way.xz - slope * (h * clouds.thick);
            // Moved a little up or down, so that its layers do not show with a low sun.
            let layer = h + (grained - 0.5) / f32(textureDimensions(lights).z);
            let found = light_before(base, layer);
            var shaded = found.r;
            if t < 10000.0 && seen.through > 0.4 && shaded < 8.0 {
                let near = 35.0 + t * 0.004;
                for (var k = 0; k < 2; k++) {
                    let far = near * select(1.0, 3.0, k == 1);
                    let p = way + to_sun * far;
                    let hp = h + to_sun.y * far / clouds.thick;
                    if hp < 1.0 {
                        var other = body(p, hp, weather, wide);
                        if k == 0 && t < 5000.0 && other > 0.0 {
                            other = max(carve(other, p, hp, weather.y, wide, 1e6), 0.0);
                        } else {
                            other = over(other, 0.12);
                        }
                        shaded += loss(other, hp, weather.z) * near * select(1.0, 2.0, k == 1) * 0.6;
                    }
                }
            }
            // Light that was turned aside once, and more often: that goes deeper and has less
            // direction.
            let once = round.x * exp(-shaded);
            // The last part fades slowly, as light does that wanders through a thick cloud.
            let often = round.y * 0.85 * exp(-shaded * 0.34) + round.z * 0.85 / (1.0 + shaded * 0.3);
            let from_sky = clouds.sky * mix(0.5, 1.0, h) * (0.2 + 0.8 / (1.0 + found.g * 0.045));
            let from_ground = clouds.ground * (1.0 - h) * 0.5;
            let light = sun * (once + often) * 1.3 + (from_sky + from_ground) * mix(1.4, 0.7, dense) * mix(1.0, 0.6, weather.z);
            let after = exp(-lost * fine);
            let taken = seen.through * (1.0 - after);
            seen.light += light * taken;
            seen.through *= after;
            middle += t * taken;
            weight += taken;
            front = min(front, t);
            back = max(back, from_here + fine);
            from_here += fine;
        }
        // Rays end a little early, so nothing is left of the last two hundredths.
        let left = saturate((seen.through - 0.02) / 0.98);
        seen.light *= (1.0 - left) / max(1.0 - seen.through, 1e-4);
        seen.through = left;
        // Clouds end softly where rays do. A closed layer goes on behind that, and the bright
        // clear sky must not show under it.
        let ends = smoothstep(END * 0.6, END, middle / max(weight, 1e-6));
        let faded = 1.0 - ends * (1.0 - closed);
        seen.light *= faded;
        seen.through = 1.0 - (1.0 - seen.through) * faded;
    }
    // A closed layer also goes on where a ray ends under it. The air there is in its shade, and
    // without this the clear sky would be a bright line along the horizon.
    if HAS_VOLUME && clouds.altitude < clouds.bottom && limit > END && to_ground(height, direction.y) < 0.0 {
        let last = height_after(height, direction.y, END * 0.001) * 1000.0;
        let under = 1.0 - smoothstep(clouds.bottom + clouds.thick * 0.2, clouds.bottom + clouds.thick, last);
        let taken = seen.through * under * closed;
        seen.light += clouds.sky * 0.5 * taken;
        seen.through -= taken;
        middle += END * taken;
        weight += taken;
        front = min(front, END);
        back = max(back, select(0.0, END, taken > 0.0));
    }

    let high_height = clouds.high_altitude * 0.001;
    var sheet = vec4f(0.0, 0.0, 0.0, 1.0);
    // Not if other clouds hide it.
    if seen.through > 0.0 || clouds.altitude > clouds.bottom {
        let high_sun = air.sun * sun_at(high_height, sun_after(direction, 0.0));
        sheet = high_layer(direction, limit, high_sun, along, grained);
    }
    var away = middle / max(weight, 1e-6);
    if weight <= 0.0 {
        away = END;
        if sheet.a < 1.0 {
            let ways = to_height(height, direction.y, high_height) * 1000.0;
            away = select(ways.y, ways.x, ways.x > 0.0);
            front = away * 0.99;
            back = away;
        }
    }
    if clouds.altitude < clouds.high_altitude {
        seen.light += seen.through * sheet.rgb;
    } else {
        seen.light = sheet.rgb + sheet.a * seen.light;
    }
    seen.through *= sheet.a;
    return Met(seen.light, seen.through, front, away, back);
}

// What gets through the air between two places on a ray, in metres. The haze only knows the
// average of all colours. But far clouds are seen through air that takes away the blue, and with
// the average they would be bluer than the sky around them.
fn color_left(direction: vec3f, start: f32, end: f32) -> vec3f {
    var lost = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let at = mix(start, end, (f32(i) + 0.5) / 4.0) * 0.001;
        let height = height_after(air.height, direction.y, at);
        lost += air.molecules * exp(-height / 8.0) + (air.dust + air.dust_takes) * exp(-height / 1.2)
            + air.ozone * max(1.0 - abs(height - 25.0) / 15.0, 0.0);
    }
    return exp(-lost * (end - start) * 0.001 / 4.0);
}

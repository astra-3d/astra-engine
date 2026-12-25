// What is around a surface and in the picture. The way of mirrored light is followed through the
// picture until something stands in it. Needs `behind.wgsl`.

// So many steps at most, and so many pixels for each if fewer are enough.
const MARCH_STEPS = 48.0;
const MARCH_PIXELS = 14.0;

// The depth between the pixels, without the stairs from one to the next.
fn even_depth(uv: vec2f) -> f32 {
    let size = vec2f(textureDimensions(solid_depth));
    let at = uv * size - 0.5;
    let part = fract(at);
    let from_ = (floor(at) + 0.5) / size;
    let one = 1.0 / size;
    let top = mix(depth_behind(from_), depth_behind(from_ + vec2f(one.x, 0.0)), part.x);
    let low = mix(depth_behind(from_ + vec2f(0.0, one.y)), depth_behind(from_ + one), part.x);
    return mix(top, low, part.y);
}

// The wider the light is spread, the smaller is the version of the picture.
fn blur_of(spread: f32, first: vec3f, there: vec3f) -> f32 {
    let wide = spread * length((there.xy - first.xy) * vec2f(textureDimensions(solid_depth)));
    let levels = f32(textureNumLevels(solid_picture) - 1u);
    return log2(max(wide, 1.0)) / max(levels, 1.0);
}

// What is seen in a direction, and in alpha how sure that is. 0 is for "look at the sky".
fn march(place: vec3f, way: vec3f, spread: f32) -> vec4f {
    // On the screen a ray is a straight line, and its depth, 1 divided by the distance, changes
    // evenly on it. A ray that goes away from the camera ends at a point of the screen.
    let clip = view.view_projection * vec4f(place, 1.0);
    let clip_way = view.view_projection * vec4f(way, 0.0);
    let first = vec3f(clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5, clip.z / clip.w);
    // Towards the camera, not further than most of the way to it.
    let most = select(-0.9 * clip.w / min(clip_way.w, -1e-6), 0.0, clip_way.w > 1e-4 * clip.w);
    var last = vec3f(clip_way.xy / max(clip_way.w, 1e-6) * vec2f(0.5, -0.5) + 0.5, 0.0);
    if most > 0.0 {
        let end = clip + clip_way * min(most, 1e5);
        last = vec3f(end.xy / end.w * vec2f(0.5, -0.5) + 0.5, end.z / end.w);
    }
    let line = last - first;
    // Not out of the picture.
    let room = select(-first.xy, 1.0 - first.xy, line.xy > vec2f()) / select(line.xy, vec2f(1e-9), abs(line.xy) < vec2f(1e-9));
    let end = min(min(abs(room.x), abs(room.y)), 1.0);
    let size = vec2f(textureDimensions(solid_depth));
    let pixels = length(line.xy * end * size);
    let toward = dot(way, -place) * inverseSqrt(max(dot(place, place), 1e-20));
    // The sides that face away from the camera are not in the picture.
    let sure = (1.0 - smoothstep(0.35, 0.8, spread)) * (1.0 - smoothstep(0.4, 0.8, toward));
    if sure <= 0.0 || pixels < 2.0 {
        return vec4f();
    }
    let steps = clamp(ceil(pixels / MARCH_PIXELS), 8.0, MARCH_STEPS);
    var before = min(1.5 / pixels, 1.0);
    var is_behind = false;
    var deep_before = 0.0;
    var far_before = clip.z / first.z;
    // What was found so far, and how much of the light it is.
    var seen = vec4f();
    for (var i = 1.0; i <= steps; i += 1.0) {
        let step = i / steps;
        // Closer together near the surface, where one sees more of it.
        let next = max(step * sqrt(step), before);
        let here = first + line * (next * end);
        let was_behind = is_behind;
        let found = depth_behind(here.xy);
        is_behind = found > here.z;
        let far_here = clip.z / here.z;
        let deep_here = far_here - clip.z / max(found, 1e-9);
        // From behind one thing to right behind another, which it met where the first one hid it.
        let is_next = is_behind && was_behind && deep_here < abs(far_here - far_before)
            && deep_before > 2.0 * deep_here;
        deep_before = deep_here;
        far_before = far_here;
        if is_next {
            let edge = min(here.xy, 1.0 - here.xy);
            let part = (1.0 - seen.a) * smoothstep(0.0, 0.08, min(edge.x, edge.y));
            let light = blurred(solid_picture, solid_sampler, here.xy, blur_of(spread, first, here));
            seen += vec4f(light.rgb, 1.0) * part;
        }
        // Only where it goes from before a thing to behind it.
        if is_behind && !was_behind {
            var near = before;
            var far = next;
            for (var j = 0; j < 5; j++) {
                let middle = (near + far) * 0.5;
                let there = first + line * (middle * end);
                if depth_behind(there.xy) > there.z {
                    far = middle;
                } else {
                    near = middle;
                }
            }
            // From a pixel before it to one behind it, where the ray meets the depth between the
            // pixels. Without this there are rings.
            let one = 1.0 / pixels;
            let behind = first + line * (far * end);
            let deep_there = clip.z / behind.z - clip.z / depth_behind(behind.xy);
            near = max(near - one, min(near, one));
            far = min(far + one, 1.0);
            var a = first + line * (near * end);
            var b = first + line * (far * end);
            var there = b;
            for (var j = 0; j < 3; j++) {
                let above = max(a.z - even_depth(a.xy), 0.0);
                let below = max(even_depth(b.xy) - b.z, 0.0);
                there = mix(a, b, above / max(above + below, 1e-12));
                if even_depth(there.xy) > there.z {
                    b = there;
                } else {
                    a = there;
                }
            }
            // It may have gone behind the edge of a thing, and nobody knows how thick that is. The
            // further behind, the less likely it has met it. Right at the edge one pixel differs
            // much from the next, so this looks a little further in.
            let in_ = first + line * (min(far + 2.0 * one, 1.0) * end);
            let away = clip.z / in_.z;
            let deep_in = away - clip.z / even_depth(in_.xy);
            let deep = select(deep_in, max(deep_in, deep_there), far * pixels < 40.0);
            let slack = 1.25 * abs(away - clip.z / max((first + line * (near * end)).z, 1e-9));
            // Even less so next to where it begins, or the outline of a thing has a rim of teeth.
            let doubt = 1.0 + 12.0 * (1.0 - smoothstep(2.0, 40.0, far * pixels));
            var meets = 1.0 - smoothstep(0.05, 0.4, (deep - slack) * doubt / (0.3 + 0.1 * away));
            // Only a corner of something was there, and the ray is past it already.
            if deep_in < 0.0 {
                meets = 0.0;
            }
            if meets > 0.0 {
                let edge = min(there.xy, 1.0 - there.xy);
                let inside = smoothstep(0.0, 0.08, min(edge.x, edge.y));
                let blur = blur_of(spread, first, there);
                let part = (1.0 - seen.a) * meets * inside;
                seen += vec4f(blurred(solid_picture, solid_sampler, there.xy, blur).rgb, 1.0) * part;
            }
        }
        before = next;
        if next >= 1.0 || seen.a > 0.98 {
            break;
        }
    }
    return vec4f(seen.rgb / max(seen.a, 1e-4), seen.a * sure);
}

// By how much the light of a surface changes with what is in the picture in place of the sky.
fn from_picture(place: vec3f, top: Mirrored) -> vec3f {
    // What mirrors next to nothing is not worth the way.
    if max(top.share.r, max(top.share.g, top.share.b)) < 0.01 {
        return vec3f();
    }
    let found = march(place, top.way, top.spread);
    return (found.rgb - top.light) * top.share * found.a;
}

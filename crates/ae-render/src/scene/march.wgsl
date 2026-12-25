// What is around a surface and in the picture. The way of mirrored light is followed through the
// picture until something stands in it. Needs `behind.wgsl`.

const MARCH_STEPS = 28;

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
    var before = min(1.5 / pixels, 1.0);
    for (var i = 1; i <= MARCH_STEPS; i++) {
        let step = f32(i) / f32(MARCH_STEPS);
        // Closer together near the surface, where one sees more of it.
        let next = max(step * sqrt(step), before);
        let here = first + line * (next * end);
        let found = depth_behind(here.xy);
        if found > here.z {
            var near = before;
            var far = next;
            for (var j = 0; j < 6; j++) {
                let middle = (near + far) * 0.5;
                let there = first + line * (middle * end);
                if depth_behind(there.xy) > there.z {
                    far = middle;
                } else {
                    near = middle;
                }
            }
            let there = first + line * (far * end);
            let solid = depth_behind(there.xy);
            // Behind a thing that is not that thick, the ray goes on. How thick nobody knows.
            let deep = clip.z / there.z - clip.z / solid;
            let start = first + line * (near * end);
            let step_deep = abs(clip.z / there.z - clip.z / max(start.z, 1e-9));
            if solid > there.z && deep < step_deep + 0.1 + 0.01 * clip.z / there.z {
                let edge = min(there.xy, 1.0 - there.xy);
                let inside = smoothstep(0.0, 0.08, min(edge.x, edge.y));
                // The wider the light is spread, the smaller is the version of the picture.
                let wide = spread * length((there.xy - first.xy) * size);
                let levels = f32(textureNumLevels(solid_picture) - 1u);
                let blur = log2(max(wide, 1.0)) / max(levels, 1.0);
                return vec4f(blurred(solid_picture, solid_sampler, there.xy, blur).rgb, sure * inside);
            }
        }
        before = next;
        if next >= 1.0 {
            break;
        }
    }
    return vec4f();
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

// What a surface can have besides colour, roughness and metal: a coat of varnish, fibres, scratches
// in one direction, and light that goes in and comes out elsewhere. Only for kinds that say so.

struct Layered {
    normal: vec3f,
    color: vec3f,
    straight: vec3f,
    roughness: f32,
    metallic: f32,
    // Along the scratches, and how much longer the shine is across them, from 0 to 1.
    along: vec3f,
    stretch: f32,
    coat: f32,
    coat_roughness: f32,
    coat_normal: vec3f,
    fuzz: vec3f,
    fuzz_roughness: f32,
    inside: vec3f,
    thin: f32,
    // How much of the light of what is below gets out to the eye.
    left: f32,
}

fn fifth(a: f32) -> f32 {
    let b = a * a;
    return b * b * a;
}

// How much light the fibres send to the eye from an even sky: a curve that was fitted to the sum
// of what `reflect_layers` has for them.
fn fuzz_share(n_eye: f32, roughness: f32) -> f32 {
    let edge = (1.291 - 0.977 * roughness) * pow(1.0 - n_eye, 3.443 - 2.101 * roughness);
    return edge + 0.182 * roughness * roughness;
}

fn length_one(way: vec3f) -> vec3f {
    return way * inverseSqrt(max(dot(way, way), 1e-20));
}

fn layered(at: Pixel, looks: Surface) -> Layered {
    var l: Layered;
    l.normal = length_one(looks.normal);
    l.color = max(looks.color, vec3f());
    l.metallic = clamp(looks.metallic, 0.0, 1.0);
    l.straight = mix(vec3f(0.04), l.color, l.metallic);
    l.roughness = clamp(looks.roughness, 0.05, 1.0);
    l.left = 1.0;
    let n_eye = clamp(dot(l.normal, at.eye), 0.0, 1.0);
    if HAS_STRETCH {
        l.stretch = clamp(looks.stretch, 0.0, 0.95);
        let along = looks.scratches - l.normal * dot(looks.scratches, l.normal);
        // Without a direction there is nothing to stretch, but the shine still needs one.
        let far = dot(along, along);
        l.stretch *= smoothstep(0.0, 0.01, far);
        let side = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(l.normal.y) > 0.7);
        l.along = length_one(select(cross(side, l.normal), along, far > 1e-6));
    }
    if HAS_INSIDE {
        l.inside = clamp(looks.inside, vec3f(), vec3f(1.0)) * (1.0 - l.metallic);
        l.thin = clamp(looks.thin, 0.0, 1.0);
    }
    if HAS_FUZZ {
        l.fuzz = clamp(looks.fuzz, vec3f(), vec3f(1.0));
        l.fuzz_roughness = clamp(looks.fuzz_roughness, 0.3, 1.0);
        let most = max(l.fuzz.r, max(l.fuzz.g, l.fuzz.b));
        l.left *= 1.0 - most * min(fuzz_share(n_eye, l.fuzz_roughness), 1.0);
    }
    if HAS_COAT {
        l.coat = clamp(looks.coat, 0.0, 1.0);
        l.coat_roughness = clamp(looks.coat_roughness, 0.03, 1.0);
        l.coat_normal = length_one(looks.coat_normal);
        let coat_eye = clamp(dot(l.coat_normal, at.eye), 0.0, 1.0);
        l.left *= 1.0 - l.coat * (0.04 + 0.96 * fifth(1.0 - coat_eye));
    }
    return l;
}

// The GGX shine of `reflect_sun` without the colour, for a light that looks `size` large.
fn shine_of(normal: vec3f, eye: vec3f, toward: vec3f, half: vec3f, roughness: f32, size: f32) -> f32 {
    let n_light = max(dot(normal, toward), 0.0);
    let n_eye = max(dot(normal, eye), 1e-4);
    let n_half = max(dot(normal, half), 0.0);
    let a = roughness * roughness;
    let a2 = a * a + size * size * 0.25;
    let spread = n_half * n_half * (a2 - 1.0) + 1.0;
    let k = a * 0.5;
    let seen = 0.25 / ((n_light * (1.0 - k) + k) * (n_eye * (1.0 - k) + k));
    return a2 / (spread * spread) * seen * n_light;
}

// The same with scratches: narrow along them and wide across.
fn stretched(l: Layered, eye: vec3f, toward: vec3f, half: vec3f, size: f32) -> f32 {
    let n_light = max(dot(l.normal, toward), 0.0);
    let n_eye = max(dot(l.normal, eye), 1e-4);
    let a = l.roughness * l.roughness;
    let narrow = max(a * (1.0 - l.stretch), 0.002) + size * 0.5;
    let wide = min(a * (1.0 + l.stretch), 1.0) + size * 0.5;
    let across = cross(l.normal, l.along);
    let h = vec3f(dot(half, l.along) / narrow, dot(half, across) / wide, dot(half, l.normal));
    let spread = dot(h, h);
    let k = a * 0.5;
    let seen = 0.25 / ((n_light * (1.0 - k) + k) * (n_eye * (1.0 - k) + k));
    return seen * n_light / (narrow * wide * spread * spread);
}

// The light of the sun or a lamp that it sends to the eye, for a brightness of 1.
fn reflect_layers(l: Layered, eye: vec3f, toward: vec3f, size: f32) -> vec3f {
    let half = length_one(toward + eye);
    let away = fifth(1.0 - clamp(dot(eye, half), 0.0, 1.0));
    let fresnel = l.straight + (1.0 - l.straight) * away;
    let n_light = dot(l.normal, toward);
    var lights = vec3f(max(n_light, 0.0));
    var out = vec3f();
    if HAS_INSIDE {
        // Light that wanders below the surface comes out behind the edge of the shadow, each colour
        // as far as `inside` says. With this power, all of it together stays the same.
        let far = l.inside * (0.6 * (1.0 - l.thin));
        lights = pow(max((n_light + far) / (1.0 + far), vec3f()), 1.0 + 2.0 * far);
        // Through a leaf it comes from behind, and more so where one looks at the light.
        let ahead = max(-dot(eye, toward), 0.0);
        let through = max(-n_light, 0.0) * (0.6 + 0.8 * ahead * ahead * ahead * ahead);
        out += l.inside * (l.thin * through);
    }
    out += (1.0 - fresnel) * (1.0 - l.metallic) * l.color * lights;
    var shine: f32;
    if HAS_STRETCH {
        shine = stretched(l, eye, toward, half, size);
    } else {
        shine = shine_of(l.normal, eye, toward, half, l.roughness, size);
    }
    out += shine * fresnel;
    if HAS_FUZZ {
        // Fibres that stand up send light back where it only touches them (Estevez and Kulla,
        // "Production Friendly Microfacet Sheen BRDF", 2017).
        let n_half = clamp(dot(l.normal, half), 0.0, 1.0);
        let n_eye = max(dot(l.normal, eye), 1e-3);
        let thin = 1.0 / (l.fuzz_roughness * l.fuzz_roughness);
        let stand = (2.0 + thin) * 0.5 * pow(max(1.0 - n_half * n_half, 1e-6), thin * 0.5);
        let light = max(n_light, 0.0);
        out = out + l.fuzz * (stand * light * 0.25 / max(light + n_eye - light * n_eye, 1e-3));
    }
    out *= l.left;
    if HAS_COAT {
        let mirrored = l.coat * (0.04 + 0.96 * away);
        out = out * (1.0 - mirrored)
            + mirrored * shine_of(l.coat_normal, eye, toward, half, l.coat_roughness, size);
    }
    return out;
}

// The light of everything around it. `top` is what the uppermost layer mirrors.
fn layers_around(l: Layered, eye: vec3f, top: ptr<function, Mirrored>) -> vec3f {
    var normal = l.normal;
    var roughness = l.roughness;
    if HAS_STRETCH {
        // A mirror of scratches is as if its normal turned towards the eye, across them.
        let turned_ = length_one(eye - l.along * dot(eye, l.along));
        normal = length_one(mix(normal, turned_, l.stretch * 0.5));
        roughness = mix(roughness, min(roughness * 1.2, 1.0), l.stretch);
    }
    *top = mirrored_by(eye, normal, l.straight, roughness);
    var out = (1.0 - (*top).share) * (1.0 - l.metallic) * l.color * dull_around(l.normal);
    out += (*top).share * (*top).light;
    if HAS_INSIDE {
        out += l.inside * (l.thin * 0.6) * dull_around(-l.normal);
    }
    out *= l.left;
    (*top).share *= l.left;
    if HAS_FUZZ {
        let n_eye = clamp(dot(l.normal, eye), 0.0, 1.0);
        out += l.fuzz * fuzz_share(n_eye, l.fuzz_roughness) * dull_around(l.normal);
    }
    if HAS_COAT {
        var coat = mirrored_by(eye, l.coat_normal, vec3f(0.04), l.coat_roughness);
        coat.share *= l.coat;
        out += coat.share * coat.light;
        if l.coat > 0.0 {
            *top = coat;
        }
    }
    return out;
}

// How surfaces look in the light of the sun and of lamps.

const LIGHT_PI = 3.14159265;

// The light of the sun that a surface sends to the eye, for a sun of brightness 1. Dull
// light plus the GGX model for the shine, with the usual approximations.
fn reflect_sun(normal: vec3f, eye: vec3f, sun: vec3f, color: vec3f, roughness: f32, metallic: f32) -> vec3f {
    let n_sun = dot(normal, sun);
    if n_sun <= 0.0 {
        return vec3f(0.0);
    }
    let n_eye = max(dot(normal, eye), 1e-4);
    let half = normalize(sun + eye);
    let n_half = max(dot(normal, half), 0.0);
    let a = roughness * roughness;
    let spread = n_half * n_half * (a * a - 1.0) + 1.0;
    let distribution = a * a / (LIGHT_PI * spread * spread);
    let k = a * 0.5;
    let shadowing = 0.25 / ((n_sun * (1.0 - k) + k) * (n_eye * (1.0 - k) + k));
    let straight = mix(vec3f(0.04), color, metallic);
    // Where the eye is in the same direction as the sun, rounding can make the cosine larger than
    // 1. `pow` of something below 0 is not a number on some graphics cards, and a black pixel.
    let missing = 1.0 - clamp(dot(eye, half), 0.0, 1.0);
    let missing2 = missing * missing;
    let fresnel = straight + (1.0 - straight) * (missing2 * missing2 * missing);
    let dull = (1.0 - fresnel) * (1.0 - metallic) * color;
    // Both parts are multiplied by pi, so that a white surface facing a sun of
    // brightness 1 has brightness 1.
    return (dull + LIGHT_PI * distribution * shadowing * fresnel) * n_sun;
}

// A surface as `reflect_lamp` needs it: what is the same for all lamps.
struct Skin {
    n_eye: f32,
    // The square of the width of the shine.
    a2: f32,
    k: f32,
    // The part of the shine that does not depend on the lamp.
    shine: f32,
    straight: vec3f,
    dull: vec3f,
}

fn skin_of(normal: vec3f, eye: vec3f, color: vec3f, roughness: f32, metallic: f32) -> Skin {
    let n_eye = max(dot(normal, eye), 1e-4);
    let a = roughness * roughness;
    let k = a * 0.5;
    return Skin(
        n_eye,
        a * a,
        k,
        0.25 / (n_eye * (1.0 - k) + k),
        mix(vec3f(0.04), color, metallic),
        (1.0 - metallic) * color,
    );
}

// The same as `reflect_sun`, for surfaces with many lamps. It gets the cosines between the
// directions to the lamp, to the eye and away from the surface. `wider` is added to the square
// of the width of the shine, for lamps with a size.
fn reflect_lamp(skin: Skin, n_lamp: f32, eye_lamp: f32, wider: f32) -> vec3f {
    // The direction half way between lamp and eye has this length before it is normalised.
    let half = inverseSqrt(max(2.0 + 2.0 * eye_lamp, 1e-6));
    let n_half = min((n_lamp + skin.n_eye) * half, 1.0);
    let missing = 1.0 - min((1.0 + eye_lamp) * half, 1.0);
    let missing2 = missing * missing;
    let fresnel = skin.straight + (1.0 - skin.straight) * (missing2 * missing2 * missing);
    // Wider and as much less bright, so its energy stays.
    let a2 = skin.a2 + wider;
    let spread = n_half * n_half * (a2 - 1.0) + 1.0;
    let shine = a2 * skin.shine / (spread * spread * (n_lamp * (1.0 - skin.k) + skin.k));
    return ((1.0 - fresnel) * skin.dull + shine * fresnel) * n_lamp;
}

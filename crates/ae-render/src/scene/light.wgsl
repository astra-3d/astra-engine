// How surfaces look in the light of the sun.

const PI = 3.14159265;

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
    let distribution = a * a / (PI * spread * spread);
    let k = a * 0.5;
    let shadowing = 0.25 / ((n_sun * (1.0 - k) + k) * (n_eye * (1.0 - k) + k));
    let straight = mix(vec3f(0.04), color, metallic);
    let fresnel = straight + (1.0 - straight) * pow(1.0 - max(dot(eye, half), 0.0), 5.0);
    let dull = (1.0 - fresnel) * (1.0 - metallic) * color;
    // Both parts are multiplied by pi, so that a white surface facing a sun of
    // brightness 1 has brightness 1.
    return (dull + PI * distribution * shadowing * fresnel) * n_sun;
}

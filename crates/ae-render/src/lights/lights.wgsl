// The lamps at a place, and how surfaces look in their light. `mod.rs` explains how to use it
// and `assign.rs` how lamps are found. Needs `light.wgsl`. `no_lights.wgsl` has the same
// functions for a world without lamps.
//
// All places are relative to the camera, and in the picture.

struct Lights {
    // Of a place, divided by its distance along `ahead`: the part of the picture, from its
    // middle.
    across: vec3f,
    // The square of how large a pixel is at a distance of 1, with some room.
    spread: f32,
    down: vec3f,
    // Words for each part of the picture and each slab of distance.
    stride: u32,
    ahead: vec3f,
    slab_scale: f32,
    middle: vec2f,
    slab_start: f32,
    count: u32,
}

struct Lamp {
    place: vec3f,
    // 1 divided by the square of its range, which is larger where a pixel is large.
    range: f32,
    color: vec3f,
    // The square of the radius of what shines, and in the last 8 bits how much the light is
    // stretched where pixels are long.
    radius: u32,
    // How much of a cone there is in a direction towards the lamp: `dot(cone, toward) + start`.
    cone: vec3f,
    cone_start: f32,
}

// One lamp, seen from a place.
struct LightHere {
    // The direction to the lamp.
    toward: vec3f,
    // The distance in metres.
    far: f32,
    // The light that arrives, as `sun_color` is for the sun: a white surface that faces the
    // lamp has this colour. 0 where the lamp does not reach.
    color: vec3f,
    // How large the lamp looks, as the sine of half the angle. Spread shine by it, or a smooth
    // surface has single bright pixels.
    size: f32,
}

// The way through the lamps at a place.
struct LightWalk {
    tile: u32,
    slab: u32,
    // What is left of the words, and of the bits of the current one.
    words: u32,
    word: u32,
    bits: u32,
}

const NO_LIGHT = 0xffffffffu;

const LIGHT_TILES = vec2u(48u, 27u);
const LIGHT_SLABS = 128u;

@group(3) @binding(0) var<uniform> local_lights: Lights;
@group(3) @binding(1) var<storage, read> local_lamps: array<Lamp>;
// The slabs, and then the parts of the picture row by row. The first word of each says which
// of the following ones are not 0.
@group(3) @binding(2) var<storage, read> local_masks: array<u32>;

// Begins a walk over the lamps that may reach a place.
fn lights_at(place: vec3f) -> LightWalk {
    let depth = dot(place, local_lights.ahead);
    let slab = log2(max(depth, 1e-6)) * local_lights.slab_scale + local_lights.slab_start;
    if slab < 0.0 || slab >= f32(LIGHT_SLABS) {
        // Nearer or farther than all lamps.
        return LightWalk(0u, 0u, 0u, 0u, 0u);
    }
    let at = vec2f(dot(place, local_lights.across), dot(place, local_lights.down)) / depth;
    let part = vec2u(clamp(at + local_lights.middle, vec2f(0.0), vec2f(LIGHT_TILES) - 1.0));
    let first = u32(slab) * local_lights.stride;
    let tile = (LIGHT_SLABS + part.y * LIGHT_TILES.x + part.x) * local_lights.stride;
    return LightWalk(tile, first, local_masks[tile] & local_masks[first], 0u, 0u);
}

// The number of the next lamp, or NO_LIGHT after the last one.
fn next_light(walk: ptr<function, LightWalk>) -> u32 {
    while (*walk).bits == 0u {
        if (*walk).words == 0u {
            return NO_LIGHT;
        }
        let word = countTrailingZeros((*walk).words);
        (*walk).words &= (*walk).words - 1u;
        (*walk).word = word;
        (*walk).bits = local_masks[(*walk).tile + 1u + word] & local_masks[(*walk).slab + 1u + word];
    }
    let bit = countTrailingZeros((*walk).bits);
    (*walk).bits &= (*walk).bits - 1u;
    return (*walk).word * 32u + bit;
}

fn lamp_radius2(lamp: Lamp) -> f32 {
    return bitcast<f32>(lamp.radius & 0xffffff00u);
}

// The part of the light that is left at this square of a distance. It is exactly 0 at the end
// of the range, and gets there smoothly (Karis, 2013).
fn lamp_falls(lamp: Lamp, far2: f32) -> f32 {
    let part = far2 * lamp.range;
    let end = saturate(1.0 - part * part);
    return end * end / max(far2, lamp_radius2(lamp));
}

fn lamp_cone(lamp: Lamp, toward: vec3f) -> f32 {
    let part = saturate(dot(lamp.cone, toward) + lamp.cone_start);
    return part * part;
}

// The same for a cone whose edge is spread, as it is narrow for a pixel. `spread` is the square
// of the size of the pixel, seen from the lamp. The light of the whole cone stays the same.
fn lamp_wide_cone(lamp: Lamp, toward: vec3f, spread: f32) -> f32 {
    let sharp = length(lamp.cone);
    let wider = min(spread, 1.0) * sharp;
    let part = saturate((dot(lamp.cone, toward) + lamp.cone_start + wider) / (1.0 + wider));
    // The sum over all directions, before and after. For other lamps `wider` is 0.
    let whole = sharp + lamp.cone_start - 2.0 / 3.0;
    return part * part * whole / (whole + wider / 3.0);
}

// The light of a lamp at a place, for shading of your own.
fn light_here(index: u32, place: vec3f) -> LightHere {
    let lamp = local_lamps[index];
    let way = lamp.place - place;
    // Light that is much smaller than a pixel is spread, or it would flicker.
    let spread = local_lights.spread * dot(place, place);
    let far2 = dot(way, way) + spread + 1e-12;
    let short = inverseSqrt(far2);
    let toward = way * short;
    let strength = lamp_falls(lamp, far2) * lamp_wide_cone(lamp, toward, spread * short * short);
    let size = min(sqrt(lamp_radius2(lamp)) * short, 1.0);
    return LightHere(toward, far2 * short, lamp.color * strength, size);
}

// How large a pixel is on a surface. Both sizes are 0 where that is much smaller than the light
// under a lamp, as for most surfaces that are not far away.
struct LightGrain {
    // The direction in which it is longest, for a surface that is seen from the side.
    along: vec3f,
    // The cosine between that and the direction to the eye.
    along_eye: f32,
    // The square of its size where the surface faces the camera.
    spread: f32,
    // How much larger the square is in the long direction.
    longer: f32,
}

fn light_grain(place: vec3f, normal: vec3f, eye: vec3f, skin: Skin) -> LightGrain {
    let size = local_lights.spread * dot(place, place);
    let along = eye - normal * skin.n_eye;
    let short = inverseSqrt(dot(along, along) + 1e-12);
    let longer = max(size / (skin.n_eye * skin.n_eye + 1e-6) - size - 0.25, 0.0);
    return LightGrain(along * short, dot(along, eye) * short, max(size - 0.1, 0.0), longer);
}

// The light of one lamp that a surface sends to the eye.
//
// From far away, the light under a lamp is smaller than a pixel, and would come and go while the
// camera moves. So it is spread to the size of a pixel, and gets darker by as much: the light of
// all pixels together stays the same.
fn reflect_light(index: u32, place: vec3f, normal: vec3f, eye: vec3f, skin: Skin, grain: LightGrain) -> vec3f {
    let lamp = local_lamps[index];
    let way = lamp.place - place;
    let far2 = dot(way, way) + grain.spread;
    let height = dot(normal, way);
    let part = far2 * lamp.range;
    if part >= 1.0 || height <= 0.0 {
        return vec3f(0.0);
    }
    let end = 1.0 - part * part;
    var near2 = far2;
    var short = inverseSqrt(far2);
    var strength = end * end;
    var raised = height;
    var to_eye = dot(way, eye);
    if grain.spread + grain.longer > 0.0 {
        // Raising a lamp by the size of a pixel spreads its light to all sides.
        raised = min(sqrt(height * height + grain.spread), height * 10.0);
        // In the direction in which a pixel is long, the way to the lamp is made shorter. That
        // stretches the light, up to half the range.
        let raised2 = raised * raised;
        let stretch = grain.longer * f32(lamp.radius & 0xffu) / 255.0;
        let longer = stretch / (1.0 + 4.0 * stretch * lamp.range);
        let shorter2 = raised2 / (raised2 + longer);
        let shorter = sqrt(shorter2);
        let side = dot(way, grain.along);
        near2 = max(far2 - side * side * (1.0 - shorter2), raised2);
        short = inverseSqrt(near2);
        to_eye += (raised - height) * skin.n_eye - side * (1.0 - shorter) * grain.along_eye;
        // Cones get wider with it, as they shine from the raised and nearer lamp.
        let bent = way + normal * (raised - height) - grain.along * (side * (1.0 - shorter));
        strength *= shorter * lamp_wide_cone(lamp, normalize(bent), grain.spread * short * short);
    } else {
        strength *= lamp_cone(lamp, way * short);
    }
    if strength <= 0.0 {
        return vec3f(0.0);
    }
    let radius2 = lamp_radius2(lamp);
    // Half the angle of the lamp makes the shine wider.
    let wider = 0.25 * min(radius2 * short * short, 1.0);
    strength /= max(near2, radius2);
    return reflect_lamp(skin, min(raised * short, 1.0), to_eye * short, wider) * lamp.color * strength;
}

// The light of all lamps that a surface sends to the eye, with the model and the energy of
// `reflect_sun`. `eye` is the direction to the camera.
fn reflect_lights(place: vec3f, normal: vec3f, eye: vec3f, color: vec3f, roughness: f32, metallic: f32) -> vec3f {
    var walk = lights_at(place);
    if walk.words == 0u {
        return vec3f(0.0);
    }
    let skin = skin_of(normal, eye, color, roughness, metallic);
    let grain = light_grain(place, normal, eye, skin);
    var sum = vec3f(0.0);
    // Two loops, and not `next_light`, are a little faster.
    while walk.words != 0u {
        let word = countTrailingZeros(walk.words);
        walk.words &= walk.words - 1u;
        var bits = local_masks[walk.tile + 1u + word] & local_masks[walk.slab + 1u + word];
        while bits != 0u {
            sum += reflect_light(word * 32u + countTrailingZeros(bits), place, normal, eye, skin, grain);
            bits &= bits - 1u;
        }
    }
    // Far below what the picture can hold.
    return min(sum, vec3f(30000.0));
}

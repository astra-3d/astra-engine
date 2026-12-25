// How fine a mesh with loose parts is drawn, for all shaders that draw a part of it. `grains.rs`
// explains bands, rungs and pieces. Needs `scene.wgsl`.

struct Mesh {
    center: vec3f,
    radius: f32,
    // Where the materials of its parts begin, for one with cells.
    first_bucket: u32,
    bucket_count: u32,
    levels: u32,
    // Where its head in the pool is and 1, or 0 for a mesh without cells.
    cells: u32,
    errors: vec4f,
    // The same for a mesh with loose parts, or 0.
    grains: u32,
    // From this band on it can be drawn as a whole.
    far_band: f32,
    // Where the last rungs of pieces end.
    last_band: f32,
    // It gets smaller on the way to this distance, and is gone there. 0 for one that stays.
    reach: f32,
}

// From so many radii away on, a thing has one allowance. The same as in `grains.rs`.
const FAR: f32 = 4.0;

// How an instance is seen from the camera, in the measures of its mesh.
struct Eye {
    at: vec3f,
    // What is allowed at a distance of one metre.
    allowance: f32,
    // What is allowed in any case, in metres.
    least: f32,
    // Only for one with loose parts. The band of the whole, and how much that counts instead of
    // the distance of each place.
    whole: f32,
    one: f32,
    last: f32,
    is_banded: bool,
    // What cells allow at least, as nothing finer is there yet, in metres.
    floor: f32,
    // The band of the whole if everything were there, and whether it is far away then.
    wanted: f32,
    wants_whole: bool,
    // It is drawn as a whole, and not in pieces and cells.
    is_far: bool,
}

fn band_of(allowed: f32) -> f32 {
    return log2(max(allowed, 1e-12)) * 2.0 + 40.0;
}

fn allowed_in(band: f32) -> f32 {
    return exp2((band - 40.0) * 0.5);
}

fn metres(eye: Eye, far: f32) -> f32 {
    return max(eye.allowance * far, eye.least);
}

// `allowance` is what is allowed at a distance of one metre in the world, and what is allowed
// everywhere, in metres. `floors` are the bands
// below which the whole and the cells are not there, see `stream.rs`.
fn eye_on(instance: Instance, mesh: Mesh, sector: vec2f, camera: vec3f, allowance: vec2f, floors: vec2f) -> Eye {
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    // The inverse of the matrix with these rows.
    let a = cross(y, z);
    let b = cross(z, x);
    let c = cross(x, y);
    let whole = dot(x, a);
    let way = -place(instance, sector, vec3f(), camera);
    // Something that is squeezed in one direction may be seen from there.
    let long = vec3f(
        length(vec3f(x.x, y.x, z.x)),
        length(vec3f(x.y, y.y, z.y)),
        length(vec3f(x.z, y.z, z.z)),
    );
    let least = min(long.x, min(long.y, long.z));
    let most = max(long.x, max(long.y, long.z));
    var eye: Eye;
    eye.at = (a * way.x + b * way.y + c * way.z) / whole;
    eye.allowance = allowance.x * least / max(most, 1e-30);
    eye.least = allowance.y / max(most, 1e-30);
    eye.floor = allowed_in(floors.y);
    if mesh.grains != 0u {
        let far = distance(eye.at, mesh.center);
        let radii = far / max(mesh.radius, 1e-30);
        eye.is_banded = true;
        eye.last = mesh.last_band;
        eye.whole = band_of(metres(eye, max(far - 0.5 * mesh.radius, 0.0)));
        eye.one = saturate(radii - FAR + 1.0);
        if radii >= FAR {
            // Pieces cannot get coarser than their last rungs. What was held up there catches up.
            eye.whole = min(eye.whole, eye.last + 6.0 * log2(radii / FAR));
            eye.is_far = eye.whole >= mesh.far_band;
        }
        eye.wanted = eye.whole;
        eye.wants_whole = eye.is_far;
        if floors.x > mesh.far_band + 0.02 {
            // Its pieces are not there yet.
            eye.is_far = true;
            eye.whole = max(eye.whole, floors.x);
        }
    }
    return eye;
}

// The band at a place of a mesh with loose parts that is not drawn as a whole.
fn band_at(eye: Eye, far: f32) -> f32 {
    return min(mix(band_of(metres(eye, far)), eye.wanted, eye.one), eye.last);
}

// What is allowed so far from the eye, in metres.
fn allowed_at(eye: Eye, far: f32) -> f32 {
    return max(wanted_at(eye, far), eye.floor);
}

// How a band is written for `stream.rs`: larger is finer, and 0 is nothing.
fn ask_for(band: f32) -> u32 {
    return 1u + u32(clamp(200.0 - band, 0.0, 1000.0) * 16.0);
}

// The same if everything were there.
fn wanted_at(eye: Eye, far: f32) -> f32 {
    if eye.is_banded {
        return allowed_in(band_at(eye, far));
    }
    return metres(eye, far);
}

// How large it still is, from 1 to 0 at the end of its reach.
fn still(instance: Instance, mesh: Mesh, sector: vec2f, camera: vec3f) -> f32 {
    if mesh.reach <= 0.0 {
        return 1.0;
    }
    let far = length(place(instance, sector, vec3f(), camera));
    return saturate((mesh.reach - far) / (mesh.reach * 0.2));
}

// An upper bound for how much the matrix stretches any direction. Exact without shear.
fn stretch(instance: Instance) -> f32 {
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    let s = transpose(m) * m;
    let sums = abs(s[0]) + abs(s[1]) + abs(s[2]);
    return sqrt(max(sums.x, max(sums.y, sums.z)));
}

// Whether a ball may be in the picture.
fn is_in(view: View, instance: Instance, sector: vec2f, middle: vec3f, radius: f32) -> bool {
    let center = place(instance, sector, middle, view.camera);
    let reach = radius * stretch(instance) + view.reach;
    for (var i = 0u; i < 5u; i++) {
        let plane = view.planes[i];
        if dot(plane.xyz, center) + plane.w < -reach {
            return false;
        }
    }
    return true;
}

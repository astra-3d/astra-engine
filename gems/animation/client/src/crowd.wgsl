// Works out the bones of everybody who can be seen. One thread takes one character, and goes
// through its joints from the parents to the children.

struct Now {
    // In parts of a second, see `UNIT`. It begins again at the end of the numbers.
    time: u32,
    count: u32,
    // How much of the last tick is shown, from 0 to 1.
    fraction: f32,
    padding: u32,
}

struct Character {
    // Its place among the instances.
    slot: u32,
    // Its first row among the poses, which is that of its first bone.
    pose: u32,
    // Its first row among the rigs.
    rig: u32,
    flags: u32,
    // The first row of the movement, and how many samples it has. For a hero they are the poses
    // after the last two ticks.
    samples: u32,
    steps: u32,
    start: u32,
    // How long it takes at its speed.
    period: u32,
    // When it has gone over to this movement, and how long that takes.
    fade_end: u32,
    fade: u32,
    padding: vec2u,
}

const LOOPS: u32 = 1u;
const BACKWARDS: u32 = 2u;
// Its pose comes from the CPU.
const HERO: u32 = 4u;
// A quarter of a second. A pose that was shown longer ago is not worth going on from.
const RECENT: u32 = 1024u;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> sectors: array<vec2f>;
// For each character: a row in front of its bones, three rows for each bone, the spots of the
// joints as they were shown last in two rows each, and the matrices of the joints.
@group(0) @binding(3) var<storage, read_write> poses: array<vec4f>;
// For each rig: a row with counts, its ball, the parents, and the bones with four rows each.
// Movements have two rows for each joint and sample.
@group(0) @binding(4) var<storage, read> rigs: array<vec4f>;
@group(0) @binding(5) var<storage, read> characters: array<Character>;
@group(0) @binding(6) var<uniform> now: Now;
// Poses as in a movement, with two rows for each joint.
@group(0) @binding(7) var<storage, read> heroes: array<vec4f>;

// A row of a movement, or of the poses of a hero.
fn sample(is_hero: bool, row: u32) -> vec4f {
    if is_hero {
        return heroes[row];
    }
    return rigs[row];
}

fn turn(q: vec4f, v: vec3f) -> vec3f {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn mix_turns(a: vec4f, b: vec4f, part: f32) -> vec4f {
    let near = select(-b, b, dot(a, b) >= 0.0);
    return normalize(mix(a, near, part));
}

// Rows of a matrix after rows of another.
fn after(a: mat3x4f, b: mat3x4f) -> mat3x4f {
    var out: mat3x4f;
    for (var i = 0u; i < 3u; i++) {
        out[i] = a[i].x * b[0] + a[i].y * b[1] + a[i].z * b[2] + vec4f(0.0, 0.0, 0.0, a[i].w);
    }
    return out;
}

fn is_seen(instance: Instance, ball: vec4f) -> bool {
    let center = place(instance, sectors[instance.sector], ball.xyz, view.camera);
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    let s = transpose(m) * m;
    let sums = abs(s[0]) + abs(s[1]) + abs(s[2]);
    // A little more than when it is drawn, so that nobody is drawn without a pose.
    let radius = ball.w * sqrt(max(sums.x, max(sums.y, sums.z))) * 1.01 + 0.01;
    for (var i = 0u; i < 5u; i++) {
        if dot(view.planes[i].xyz, center) + view.planes[i].w < -radius {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn crowd(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= now.count {
        return;
    }
    let who = characters[id.x];
    if who.steps == 0u {
        return;
    }
    let instance = instances[who.slot];
    // The place may belong to somebody else by now.
    if instance.pose != who.pose || !is_seen(instance, rigs[who.rig + 1u]) {
        return;
    }
    let counts = bitcast<vec4u>(rigs[who.rig]);
    let joints = counts.x;
    let bones = counts.y;

    var part = 0.0;
    if who.period > 0u {
        let age = u32(max(bitcast<i32>(now.time - who.start), 0));
        if (who.flags & LOOPS) != 0u {
            part = f32(age % who.period) / f32(who.period);
        } else {
            part = min(f32(age) / f32(who.period), 1.0);
        }
    }
    if (who.flags & BACKWARDS) != 0u {
        part = 1.0 - part;
    }
    let is_hero = (who.flags & HERO) != 0u;
    if is_hero {
        part = now.fraction;
    }
    let at = part * f32(who.steps);
    let step = min(u32(at), who.steps - 1u);
    let between = at - f32(step);

    // Going over to another movement begins at the pose that was shown last, and goes a part of
    // the rest of the way in each picture.
    let head = who.pose - 1u;
    let before = bitcast<vec4u>(poses[head]);
    let passed = now.time - before.y;
    let left = bitcast<i32>(who.fade_end - now.time);
    var share = 1.0;
    if who.fade > 0u && left > 0 && before.z != 0u && passed <= RECENT {
        let whole = f32(who.fade);
        let done = smoothstep(0.0, 1.0, 1.0 - f32(left) / whole);
        let was = smoothstep(0.0, 1.0, 1.0 - min(f32(left) + f32(passed), whole) / whole);
        share = (done - was) / max(1.0 - was, 1e-5);
    }

    let shown = who.pose + bones * 3u;
    let matrices = shown + joints * 2u;
    let from_here = who.samples + step * joints * 2u;
    let to_there = from_here + joints * 2u;
    for (var i = 0u; i < joints; i++) {
        let a = from_here + i * 2u;
        let b = to_there + i * 2u;
        var rotation = mix_turns(sample(is_hero, a), sample(is_hero, b), between);
        var spot = mix(sample(is_hero, a + 1u), sample(is_hero, b + 1u), between);
        if share < 1.0 {
            rotation = mix_turns(poses[shown + i * 2u], rotation, share);
            spot = mix(poses[shown + i * 2u + 1u], spot, share);
        }
        poses[shown + i * 2u] = rotation;
        poses[shown + i * 2u + 1u] = spot;
        let x = turn(rotation, vec3f(spot.w, 0.0, 0.0));
        let y = turn(rotation, vec3f(0.0, spot.w, 0.0));
        let z = turn(rotation, vec3f(0.0, 0.0, spot.w));
        var matrix = transpose(mat4x3f(x, y, z, spot.xyz));
        let parent = bitcast<vec4u>(rigs[who.rig + 2u + i / 4u])[i % 4u];
        if parent != 0xffffffffu {
            let above = matrices + parent * 3u;
            matrix = after(mat3x4f(poses[above], poses[above + 1u], poses[above + 2u]), matrix);
        }
        poses[matrices + i * 3u] = matrix[0];
        poses[matrices + i * 3u + 1u] = matrix[1];
        poses[matrices + i * 3u + 2u] = matrix[2];
    }
    let binds = who.rig + 2u + (joints + 3u) / 4u;
    for (var i = 0u; i < bones; i++) {
        let bind = binds + i * 4u;
        let joint = matrices + bitcast<vec4u>(rigs[bind + 3u]).x * 3u;
        let bone = after(
            mat3x4f(poses[joint], poses[joint + 1u], poses[joint + 2u]),
            mat3x4f(rigs[bind], rigs[bind + 1u], rigs[bind + 2u]),
        );
        poses[who.pose + i * 3u] = bone[0];
        poses[who.pose + i * 3u + 1u] = bone[1];
        poses[who.pose + i * 3u + 2u] = bone[2];
    }
    poses[head] = bitcast<vec4f>(vec4u(counts.z, now.time, 1u, 0u));
}

// Works out the bones of everybody who can be seen. One thread takes one character, and goes
// through its joints from the parents to the children.

struct Now {
    // In parts of a second, see `UNIT`. It begins again at the end of the numbers.
    time: u32,
    count: u32,
    // How much of the last tick is shown, from 0 to 1.
    fraction: f32,
    // Counts the frames.
    frame: u32,
    // Every how many frames somebody is worked out who is small in the picture, or very small.
    paces: vec2u,
    padding: vec2u,
}

struct Character {
    // Its place among the instances.
    slot: u32,
    // Its first row among the poses, which is that of its first bone.
    pose: u32,
    // Its first row among the rigs.
    rig: u32,
    flags: u32,
    // The first row of the movement, and how many steps it has. For a hero they are its last two
    // poses.
    samples: u32,
    steps: u32,
    // When it began. For a hero, how many ticks have gone by since its last pose.
    start: u32,
    // How long it takes at its speed. For a hero, how many ticks are between its poses.
    period: u32,
    // When it has gone over to this movement, and how long that takes.
    fade_end: u32,
    fade: u32,
    // How many samples belong to one step.
    stride: u32,
    // Where the weights of its face are, or 0.
    face: u32,
}

const LOOPS: u32 = 1u;
const BACKWARDS: u32 = 2u;
// Its pose comes from the CPU.
const HERO: u32 = 4u;
// A quarter of a second. A pose that was shown longer ago is not worth going on from.
const RECENT: u32 = 1024u;
// A tenth of a second. Nobody waits longer than that for a new pose.
const LONGEST: u32 = 410u;
// Joints that are smaller than so many pixels stay still.
const FINE: f32 = 2.5;
// So many pixels tall, somebody is small, or very small. As in `crowd.rs`.
const SMALL: vec2f = vec2f(70.0, 35.0);
const NO_JOINT: u32 = 0x3fffu;
const NONE: u32 = 0xffffffffu;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> sectors: array<vec2f>;
// For each character: a row in front of its bones, three rows for each bone, the spots of the
// joints as they were shown last in two rows each, and the matrices of the joints.
@group(0) @binding(3) var<storage, read_write> poses: array<vec4f>;
// For each rig: a row with counts, its ball, where its levels begin, and from which size of a
// joint on each of them counts, with the size of the shape. A level has a row with the count of
// its joints, the joints with their parents, and the bones with four rows each.
// Movements have three rows for each joint, and then the samples, two in a row.
@group(0) @binding(4) var<storage, read> rigs: array<vec4u>;
@group(0) @binding(5) var<storage, read> characters: array<Character>;
@group(0) @binding(6) var<uniform> now: Now;
// Poses as in a movement, with two rows for each joint.
@group(0) @binding(7) var<storage, read> heroes: array<vec4f>;

struct Spot {
    turn: vec4f,
    place: vec4f,
}

fn unpack(pair: vec2u) -> vec4f {
    return vec4f(unpack2x16snorm(pair.x), unpack2x16snorm(pair.y));
}

// A sample of a movement, of those that begin at a row. All parts of it go from -1 to 1.
fn sample(first: u32, i: u32) -> vec4f {
    let row = rigs[first + i / 2u];
    return unpack(select(row.xy, row.zw, (i & 1u) == 1u));
}

// How a joint is at a step of a movement and a part of the way to the next one.
fn moved(who: Character, joints: u32, joint: u32, step: u32, between: f32) -> Spot {
    let track = who.samples + joint * 3u;
    let still = rigs[track];
    let first = who.samples + joints * 3u;
    let here = step * who.stride;
    var spot = Spot(unpack(still.xy), bitcast<vec4f>(rigs[track + 1u]));
    if still.z != NONE {
        let a = sample(first, here + still.z);
        let b = sample(first, here + who.stride + still.z);
        spot.turn = mix(a, b, between);
    }
    if still.w != NONE {
        let a = sample(first, here + still.w);
        let b = sample(first, here + who.stride + still.w);
        spot.place += bitcast<vec4f>(rigs[track + 2u]) * mix(a, b, between);
    }
    spot.turn = normalize(spot.turn);
    return spot;
}

fn turn(q: vec4f, v: vec3f) -> vec3f {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn mix_turns(a: vec4f, b: vec4f, part: f32) -> vec4f {
    let near = select(-b, b, dot(a, b) >= 0.0);
    return normalize(mix(a, near, part));
}

fn row_after(a: vec4f, b: mat3x4f) -> vec4f {
    return a.x * b[0] + a.y * b[1] + a.z * b[2] + vec4f(0.0, 0.0, 0.0, a.w);
}

// Rows of a matrix after rows of another. Without a loop that writes to `out[i]`: the compiler of
// Direct3D 12 wants to unroll everything around such a loop, and gives up.
fn after(a: mat3x4f, b: mat3x4f) -> mat3x4f {
    return mat3x4f(row_after(a[0], b), row_after(a[1], b), row_after(a[2], b));
}

// How long shadows are, in metres. Somebody has a pose too if only the shadow is seen.
const SHADOWS: f32 = 60.0;

fn is_seen(instance: Instance, ball: vec4f) -> bool {
    let center = place(instance, sectors[instance.sector], ball.xyz, view.camera);
    let m = transpose(mat3x3f(instance.row_x.xyz, instance.row_y.xyz, instance.row_z.xyz));
    let s = transpose(m) * m;
    let sums = abs(s[0]) + abs(s[1]) + abs(s[2]);
    // A little more than when it is drawn, so that nobody is drawn without a pose.
    let radius = ball.w * sqrt(max(sums.x, max(sums.y, sums.z))) * 1.01 + 0.01;
    for (var i = 0u; i < 5u; i++) {
        let plane = view.planes[i];
        let shadow = max(-dot(plane.xyz, view.sun_direction), 0.0) * SHADOWS;
        if dot(plane.xyz, center) + plane.w + shadow < -radius {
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
    if instance.pose != who.pose || !is_seen(instance, bitcast<vec4f>(rigs[who.rig + 1u])) {
        return;
    }
    let counts = rigs[who.rig];
    let joints = counts.x;
    let bones = counts.y;

    // Who is far away has fewer joints, and is not worked out in every frame.
    let head = who.pose - 1u;
    let before = bitcast<vec4u>(poses[head]);
    let passed = now.time - before.y;
    // The level of its last pose and 1, and 0 without one. Above that is its face.
    let shown_level = before.z & 3u;
    let is_shown = shown_level != 0u && before.w == who.rig && passed <= RECENT;
    let cuts = bitcast<vec4f>(rigs[who.rig + 3u]);
    let ball = bitcast<vec4f>(rigs[who.rig + 1u]);
    let far = length(place(instance, sectors[instance.sector], ball.xyz, view.camera));
    let size = max(length(instance.row_x.xyz), max(length(instance.row_y.xyz), length(instance.row_z.xyz)));
    // How many pixels a metre of the model has.
    let pixels = size / max(far * view.detail, 1e-6);
    let tall = 2.0 * cuts.w * pixels;
    let pace = select(select(1u, now.paces.x, tall < SMALL.x), now.paces.y, tall < SMALL.y);
    if is_shown && passed < LONGEST && (now.frame + id.x) % pace != 0u {
        poses[head].z = bitcast<f32>(shown_level | (who.face << 2u));
        return;
    }
    let level = select(select(0u, 1u, cuts.y * pixels < FINE), 2u, cuts.z * pixels < FINE);

    var part = 0.0;
    if who.period > 0u && (who.flags & HERO) == 0u {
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
        part = min((f32(who.start) + now.fraction) / f32(max(who.period, 1u)), 1.0);
    }
    let at = part * f32(who.steps);
    let step = min(u32(at), who.steps - 1u);
    let between = at - f32(step);

    // Going over to another movement begins at the pose that was shown last, and goes a part of
    // the rest of the way in each picture.
    let left = bitcast<i32>(who.fade_end - now.time);
    var share = 1.0;
    if who.fade > 0u && left > 0 && is_shown {
        let whole = f32(who.fade);
        let done = smoothstep(0.0, 1.0, 1.0 - f32(left) / whole);
        let was = smoothstep(0.0, 1.0, 1.0 - min(f32(left) + f32(passed), whole) / whole);
        share = (done - was) / max(1.0 - was, 1e-5);
    }

    let shown = who.pose + bones * 3u;
    let matrices = shown + joints * 2u;
    let kept = rigs[who.rig + 2u][level];
    let count = rigs[kept].x;
    for (var k = 0u; k < count; k++) {
        let entry = rigs[kept + 1u + k / 4u][k % 4u];
        let i = entry & NO_JOINT;
        let parent = (entry >> 14u) & NO_JOINT;
        var spot: Spot;
        if is_hero {
            let a = who.samples + i * 2u;
            let b = a + joints * 2u;
            spot.turn = mix_turns(heroes[a], heroes[b], part);
            spot.place = mix(heroes[a + 1u], heroes[b + 1u], part);
        } else {
            spot = moved(who, joints, i, step, between);
        }
        // What was too small to be worked out has no pose to go on from.
        if share < 1.0 && (entry >> 28u) + 1u >= shown_level {
            spot.turn = mix_turns(poses[shown + i * 2u], spot.turn, share);
            spot.place = mix(poses[shown + i * 2u + 1u], spot.place, share);
        }
        let rotation = spot.turn;
        poses[shown + i * 2u] = rotation;
        poses[shown + i * 2u + 1u] = spot.place;
        let x = turn(rotation, vec3f(spot.place.w, 0.0, 0.0));
        let y = turn(rotation, vec3f(0.0, spot.place.w, 0.0));
        let z = turn(rotation, vec3f(0.0, 0.0, spot.place.w));
        var matrix = transpose(mat4x3f(x, y, z, spot.place.xyz));
        if parent != NO_JOINT {
            let above = matrices + parent * 3u;
            matrix = after(mat3x4f(poses[above], poses[above + 1u], poses[above + 2u]), matrix);
        }
        poses[matrices + i * 3u] = matrix[0];
        poses[matrices + i * 3u + 1u] = matrix[1];
        poses[matrices + i * 3u + 2u] = matrix[2];
    }
    let binds = kept + 1u + (count + 3u) / 4u;
    for (var i = 0u; i < bones; i++) {
        let bind = binds + i * 4u;
        let joint = matrices + rigs[bind + 3u].x * 3u;
        let bone = after(
            mat3x4f(poses[joint], poses[joint + 1u], poses[joint + 2u]),
            mat3x4f(
                bitcast<vec4f>(rigs[bind]),
                bitcast<vec4f>(rigs[bind + 1u]),
                bitcast<vec4f>(rigs[bind + 2u]),
            ),
        );
        poses[who.pose + i * 3u] = bone[0];
        poses[who.pose + i * 3u + 1u] = bone[1];
        poses[who.pose + i * 3u + 2u] = bone[2];
    }
    poses[head] = bitcast<vec4f>(vec4u(counts.z, now.time, (level + 1u) | (who.face << 2u), who.rig));
}

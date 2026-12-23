// Draws the wakes of ships into a picture of the water around the camera: how the water goes up
// along x and z, how much foam there is, and how much air is in the water.
//
// A wake stands still for its ship, so it is a formula of the way behind the ship and to the
// side. Lord Kelvin found its shape: waves in an angle of 19.5 degrees to each side, highest at
// its edges, where they run 35.3 degrees off the course.

struct Point {
    // Relative to the middle of the picture.
    @location(0) place: vec2f,
    // To the left of the course.
    @location(1) side: vec2f,
    // The way behind the ship in metres, how old it is in seconds, and the speed there.
    @location(2) behind: f32,
    @location(3) age: f32,
    @location(4) speed: f32,
    // Half the width of the ship, its length and how strong its wake is.
    @location(5) ship: vec3f,
}

struct Out {
    @builtin(position) position: vec4f,
    @location(0) behind: f32,
    @location(1) across: f32,
    @location(2) age: f32,
    @location(3) speed: f32,
    @location(4) @interpolate(flat) ship: vec3f,
    @location(5) side: vec2f,
}

struct Map {
    // One divided by half the size of the picture in metres.
    scale: f32,
    // Metres in a texel.
    texel: f32,
}

@group(0) @binding(0) var<uniform> map: Map;

const GRAVITY = 9.81;
// The tangent of 19.5 degrees, and sine and cosine of 35.3 degrees.
const SPREAD = 0.3536;
const TO_SIDE = 0.5774;
const ALONG = 0.8165;

@vertex
fn vertex(in: Point) -> Out {
    let half = in.ship.x * 2.0 + 4.0 * map.texel + in.behind * SPREAD * 1.35 + in.speed * 0.5;
    var out: Out;
    let place = in.place + in.side * half;
    out.position = vec4f(place.x * map.scale, -place.y * map.scale, 0.5, 1.0);
    out.behind = in.behind;
    // Points in the middle of the ribbon have a side that is almost 0 long, only to say which
    // half they belong to.
    out.across = half * length(in.side);
    out.age = in.age;
    out.speed = in.speed;
    out.ship = in.ship;
    out.side = in.side;
    return out;
}

fn bell(x: f32) -> f32 {
    return exp(-x * x);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let half = in.ship.x;
    let speed = max(in.speed, 0.1);
    let strength = in.ship.z * smoothstep(0.5, 2.5, speed);
    let away = in.across;
    // The interpolated side points outwards on both halves.
    let out = normalize(in.side + vec2f(1e-9, 0.0));
    let edge = half + in.behind * SPREAD;
    let wide = half + 0.10 * in.behind;
    // Long after the ship, nothing is left.
    let calm = exp(-in.age / 14.0) * smoothstep(0.0, half * 1.5, in.behind);

    // The two arms.
    let number = 1.5 * GRAVITY / (speed * speed);
    let shown = smoothstep(0.35, 0.8, 1.0 / (number * map.texel * 4.0));
    let phase = number * (in.behind * ALONG + away * TO_SIDE);
    let far = pow(1.0 + in.behind / max(in.ship.y, 1.0), -0.33);
    let arm = bell((away - edge) / max(wide * 0.8, 0.5));
    // Waves of a ship are never steeper than about this.
    let steep = 0.30 * strength * calm * shown * arm * far * cos(phase);
    // Those behind the ship, across its course.
    let long = GRAVITY / (speed * speed);
    let cross_shown = smoothstep(0.35, 0.8, 1.0 / (long * map.texel * 4.0));
    let cross_steep = 0.10 * strength * calm * cross_shown * far * (1.0 - smoothstep(0.6, 1.0, away / edge))
        * cos(long * in.behind);
    let outwards = steep * TO_SIDE;
    let backwards = steep * ALONG + cross_steep;
    let behind_way = back_way(out, in.behind);

    // Foam: stirred up by the hull and the screw, and at the bow where the arms begin.
    let stirred = half * 0.9 + sqrt(in.behind) * 0.35;
    let strip = (1.0 - smoothstep(0.55, 1.0, away / stirred)) * exp(-in.age / 9.0);
    let bow = bell((away - edge) / max(half * 0.35, map.texel)) * exp(-in.behind / max(in.ship.y * 1.2, 1.0));
    // Away from the hull, the arms are only white where their waves are high.
    let crests = mix(1.0, smoothstep(-0.2, 0.9, sin(phase)), smoothstep(0.5, 1.5, in.behind / max(in.ship.y, 1.0)));
    let fast = strength * smoothstep(1.0, 6.0, speed);
    let foam = fast * max(strip * mix(0.75, 1.1, exp(-in.age / 1.5)), bow * crests);
    // Bubbles stay in the water for longer and spread.
    let air = fast * bell(away / (stirred * 0.9)) * exp(-in.age / 16.0) * smoothstep(0.0, half, in.behind);
    return vec4f(out * outwards + behind_way * backwards, foam, air);
}

// The way back along the course: square to `out`, where `behind` grows.
fn back_way(out: vec2f, behind: f32) -> vec2f {
    let square = vec2f(-out.y, out.x);
    // Pictures have y down, and so has the map with z.
    let grows = vec2f(dpdx(behind), dpdy(behind));
    return square * select(-1.0, 1.0, dot(grows, square) >= 0.0);
}

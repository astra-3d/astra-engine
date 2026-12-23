// Smooths the stairs of edges in the finished picture.
//
// Where two neighbours differ, the line between them is followed to both ends. How far away they
// are and to which side the line turns there tells where the true edge runs, and so how much of
// the pixel lies on the other side of it. That much of the neighbour's light is mixed in. All
// other pixels stay exactly as they are.

// How far a line is followed, in steps of two pixels.
override steps: i32;
// From this difference on, an edge counts wherever it is, such as one of foam or of a pattern.
override strong: f32;
// The same, in parts of the brightest pixel around.
override strong_part: f32 = 0.5;
// From this difference on, it counts if a thing ends there. Ripples and other details inside a
// surface have such differences too, and mixing those would only blur them.
override weak: f32 = 0.05;
// How much depth has to bend there, in parts of itself.
override bend: f32 = 0.01;

@group(0) @binding(0) var colors: texture_2d<f32>;
// How bright each pixel looks.
@group(0) @binding(1) var brightness: texture_2d<f32>;
@group(0) @binding(2) var depths: texture_depth_2d;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var exact_sampler: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen.
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn bright_at(place: vec2f, texel: vec2f) -> f32 {
    return textureSampleLevel(brightness, smooth_sampler, place * texel, 0.0).r;
}

// Whether a thing ends here, in front of another or at a fold. On a flat surface depth changes
// evenly from pixel to pixel, however steeply one looks at it.
fn is_outline(place: vec2f, texel: vec2f) -> bool {
    let before = textureGather(depths, exact_sampler, (place - 0.5) * texel);
    let after = textureGather(depths, exact_sampler, (place + 0.5) * texel);
    let here = before.y;
    let most = max(abs(before.z + after.x - 2.0 * here), abs(before.x + after.z - 2.0 * here));
    return most > here * bend;
}

// Where a line ends.
struct End {
    // In pixels from the middle of this one.
    away: f32,
    // How far the true edge reaches into the row of this pixel there. It is 0 if the line turns
    // to the other side, whose pixels take care of that, or just fades.
    height: f32,
    // Whether the line goes on at a right angle.
    is_corner: bool,
}

// Follows the line between a pixel and its neighbour at `side` along `way`.
fn find_end(place: vec2f, way: vec2f, side: vec2f, here: f32, there: f32, texel: vec2f) -> End {
    let difference = here - there;
    let middle = (here + there) * 0.5;
    for (var i = 0; i < steps; i++) {
        // The next two pixels in the row of this one, and their two neighbours.
        let start = f32(i) * 2.0 + 1.0;
        let corner = place + way * (start + 0.5) + side * 0.5;
        let four = textureGather(0, brightness, smooth_sampler, corner * texel);
        // They come as bottom left, bottom right, top right, top left.
        let is_row = way.x != 0.0;
        let first = select(four.wx, four.wz, is_row);
        let second = select(four.zy, four.xy, is_row);
        let is_first = side.x + side.y > 0.0;
        var own = select(second, first, is_first);
        var other = select(first, second, is_first);
        if way.x + way.y < 0.0 {
            own = own.yx;
            other = other.yx;
        }
        let goes_on = (own - other) * sign(difference) > vec2f(abs(difference) * 0.5);
        if all(goes_on) {
            continue;
        }
        let k = select(0, 1, goes_on.x);
        let away = start + f32(k);
        // 0.5 if this side has taken over both rows, and -0.5 if the other one has.
        let turned = ((own[k] + other[k]) * 0.5 - middle) / difference;
        if turned > -0.25 {
            return End(away - 0.5, 0.0, false);
        }
        let next = bright_at(place + way * away - side, texel);
        return End(away - 0.5, 0.5, (next - middle) * difference < 0.0);
    }
    return End(f32(steps) * 2.0 + 0.5, 0.0, false);
}

// How much of the pixel the true edge cuts off, for the half of the line at this end. The edge
// goes straight from its height there to 0 in the middle of the line.
fn cut_off(end: End, length: f32) -> f32 {
    // The corner of a large thing stays sharp. Small ones are nothing but corners.
    let height = end.height * select(1.0, 1.0 - smoothstep(4.0, 12.0, length), end.is_corner);
    let near = min(end.away - 0.5, length * 0.5);
    let far = min(end.away + 0.5, length * 0.5);
    return height * ((far - near) - (far * far - near * near) / length);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(brightness));
    let place = position.xy;
    let before = textureGather(0, brightness, smooth_sampler, (place - 0.5) * texel);
    let after = textureGather(0, brightness, smooth_sampler, (place + 0.5) * texel);
    let here = before.y;
    // North, south, west, east.
    let around = vec4f(before.z, after.x, before.x, after.z);
    let differences = abs(around - here);
    let edge = max(max(differences.x, differences.y), max(differences.z, differences.w));
    let brightest = max(here, max(max(around.x, around.y), max(around.z, around.w)));
    let is_strong = edge >= max(strong, brightest * strong_part);
    if !is_strong && (edge < weak || !is_outline(place, texel)) {
        return textureLoad(colors, vec2i(place), 0);
    }

    // Does the line run along the rows or along the columns? The corners help to tell.
    let north_west = before.w;
    let south_east = after.y;
    let north_east = bright_at(place + vec2f(1.0, -1.0), texel);
    let south_west = bright_at(place + vec2f(-1.0, 1.0), texel);
    let along_rows = abs(north_west - 2.0 * around.z + south_west)
        + abs(around.x - 2.0 * here + around.y) * 2.0
        + abs(north_east - 2.0 * around.w + south_east);
    let along_columns = abs(north_west - 2.0 * around.x + north_east)
        + abs(around.z - 2.0 * here + around.w) * 2.0
        + abs(south_west - 2.0 * around.y + south_east);
    let is_row = along_rows >= along_columns;
    let way = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), is_row);
    let pair = select(around.zw, around.xy, is_row);
    let is_first = abs(pair.x - here) >= abs(pair.y - here);
    let there = select(pair.y, pair.x, is_first);
    let side = way.yx * select(1.0, -1.0, is_first);

    let back = find_end(place, -way, side, here, there, texel);
    let front = find_end(place, way, side, here, there, texel);
    let length = back.away + front.away;
    let part = cut_off(back, length) + cut_off(front, length);
    // The texture mixes light and not the numbers of the screen, as an eye would.
    return textureSampleLevel(colors, smooth_sampler, (place + side * part) * texel, 0.0);
}

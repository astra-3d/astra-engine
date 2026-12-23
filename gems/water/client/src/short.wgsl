// Computes the slopes of the shorter waves for a square of 1024 m, which repeats.
//
// A wave at a place of a grid is the product of a number for the column and one for the row. So
// sine and cosine are only needed once per column, row and wave.

struct ShortWave {
    // How many times it fits into the square.
    times: vec2f,
    // How far it has come in the middle of a sector, in turns.
    turn: f32,
    padding: f32,
    // The highest slope along the wind and across it.
    slope: vec2f,
    // How much it pushes the water together along the wind and across it.
    squeeze: vec2f,
}

struct Short {
    waves: array<ShortWave, 96>,
    count: u32,
}

const SIZE = 512u;
const TURN = 6.28318531;

@group(0) @binding(0) var<uniform> short: Short;
@group(0) @binding(1) var<storage, read_write> lines: array<vec2f>;
@group(0) @binding(2) var slopes: texture_storage_2d<rgba16float, write>;

// Columns first, then rows.
@compute @workgroup_size(64)
fn fill_lines(@builtin(global_invocation_id) id: vec3u) {
    let line = id.x;
    let is_row = line >= SIZE;
    // The middle of texel 0 is half a texel from the edge of the square.
    let at = (f32(line % SIZE) + 0.5) / f32(SIZE);
    for (var i = 0u; i < short.count; i++) {
        let wave = short.waves[i];
        let turn = select(wave.times.x * at + wave.turn, wave.times.y * at, is_row);
        let angle = (turn - round(turn)) * TURN;
        lines[line * 96u + i] = vec2f(cos(angle), sin(angle));
    }
}

// Does a row and its mirror image together: there, only the sign of the sine differs.
@compute @workgroup_size(8, 8)
fn add_waves(@builtin(global_invocation_id) id: vec3u) {
    let column = id.x * 96u;
    let row = (id.y + SIZE) * 96u;
    var slope = vec2f(0.0);
    var stretch = vec2f(1.0);
    var slope_there = vec2f(0.0);
    var stretch_there = vec2f(1.0);
    for (var i = 0u; i < short.count; i++) {
        let a = lines[column + i];
        let b = lines[row + i];
        let p = a.x * b;
        let q = a.y * b;
        let steep = short.waves[i].slope;
        let squeeze = short.waves[i].squeeze;
        slope -= steep * (q.x + p.y);
        slope_there -= steep * (q.x - p.y);
        stretch -= squeeze * (p.x - q.y);
        stretch_there -= squeeze * (p.x + q.y);
    }
    slope /= max(stretch, vec2f(0.2));
    slope_there /= max(stretch_there, vec2f(0.2));
    textureStore(slopes, id.xy, vec4f(slope, slope * slope));
    textureStore(slopes, vec2u(id.x, SIZE - 1u - id.y), vec4f(slope_there, slope_there * slope_there));
}

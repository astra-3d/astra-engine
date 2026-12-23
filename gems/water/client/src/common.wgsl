// What the shaders read that draw water. Needs `scene.wgsl` and `layout.wgsl`.

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var<uniform> water: Water;
@group(1) @binding(2) var<storage, read> points: array<Point>;
@group(1) @binding(3) var<storage, read> squares: array<Square>;
@group(1) @binding(4) var shade_map: texture_2d<f32>;
@group(1) @binding(5) var shade_sampler: sampler;
@group(1) @binding(6) var short_slopes: texture_2d<f32>;
@group(1) @binding(7) var wave_sampler: sampler;
@group(1) @binding(8) var ripple_slopes: texture_2d<f32>;
@group(1) @binding(9) var foam_threads: texture_2d<f32>;
@group(1) @binding(10) var caustic_picture: texture_2d<f32>;
@group(1) @binding(11) var near_wakes: texture_2d<f32>;
@group(1) @binding(12) var far_wakes: texture_2d<f32>;
@group(1) @binding(13) var fine_slopes: texture_2d<f32>;
@group(1) @binding(14) var<storage, read> waves: array<Wave>;
// See `wash.wgsl`.
@group(1) @binding(15) var wash_surface: texture_2d_array<f32>;
@group(1) @binding(16) var wash_bends: texture_2d_array<f32>;
@group(1) @binding(17) var wash_foam: texture_2d_array<f32>;
@group(1) @binding(18) var wash_drift: texture_2d_array<f32>;

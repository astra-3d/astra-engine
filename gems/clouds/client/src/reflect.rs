//! The picture of the clouds for reflections.
//!
//! It shows the whole sky as the water under the camera mirrors it, see [`SkyCover::eye`]. A
//! picture takes [`FRAMES`] frames and is one moment, seen from one place. The two last ones are
//! moved to where their clouds are now, and the older turns slowly into the newer. So nothing
//! jumps, and nothing lags behind the camera or the wind.

use std::sync::Mutex;

use ae_gem_atmosphere_client::{AIR_WGSL, AirOnGpu, Atmosphere, SkyCover};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{PassContext, SunShade, View, wgpu, wgsl};

use crate::draw::{
    self, Drawing, FORMAT, MapOnGpu, Slot, Uniform, has_clouds, kind_of_rays, whole,
};
use crate::{CloudDrift, CloudQuality, Clouds, HighClouds};

pub const REFLECT_PASS: &str = "cloud reflection";
pub const REFLECT_RAYS_PASS: &str = "cloud reflection rays";

/// The picture has tiles of 8 x 8 texels. Of each square of this many times this many tiles, a
/// frame makes one.
const TILES: u32 = 5;
/// As `DISC_ROOM` in the shader of the air.
const DISC_ROOM: f32 = 1.2;

/// What a picture shows.
#[derive(Clone, PartialEq)]
struct Moment {
    eye: Position,
    drift: CloudDrift,
    clouds: Clouds,
    sun: Vec3,
    air: Atmosphere,
    map: wgpu::TextureView,
    has_map: bool,
}

#[derive(Default)]
struct State {
    /// What the older and the newer picture show. The newer is texture `turn % 3`, the older
    /// the one before it, and the one after it is being made.
    ready: Option<[Moment; 2]>,
    turn: usize,
    /// The one that is being made, and how many frames have worked on it.
    making: Option<(Moment, Uniform, u32)>,
    /// How many frames ago the newer one was finished.
    since: u32,
    /// What the last frame has shown.
    shown: Option<Moment>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Blend {
    to_old: [f32; 3],
    part: f32,
    to_new: [f32; 3],
    height: f32,
    clouds: f32,
    padding: [f32; 3],
}

pub struct Reflection {
    uniform: wgpu::Buffer,
    blend_uniform: wgpu::Buffer,
    /// For each [`kind_of_rays`].
    rays: [wgpu::ComputePipeline; 4],
    blend: wgpu::ComputePipeline,
    /// Light, and how high the clouds are, coarsely.
    pictures: [[wgpu::TextureView; 2]; 3],
    state: Mutex<State>,
}

/// The number of frames for one picture.
const FRAMES: u32 = TILES * TILES;

impl Moment {
    fn now(world: &World, view: &View) -> Self {
        Self {
            eye: SkyCover::eye(view.position()),
            drift: *world.resource::<CloudDrift>(),
            clouds: Clouds {
                wind: [0.0; 2],
                ..*world.resource::<Clouds>()
            },
            sun: world.resource::<Sun>().direction.normalize_or(Vec3::Y),
            air: Atmosphere {
                // It follows from the weather and changes with the height of the camera.
                overcast: 0.0,
                ..*world.resource::<Atmosphere>()
            },
            map: world.resource::<MapOnGpu>().0.clone(),
            has_map: world.contains_resource::<crate::CloudMap>(),
        }
    }

    /// The way from the eye of this moment to that of another one, in the clouds.
    fn way_to(&self, other: &Self) -> Vec3 {
        let [x, z] = [0, 1].map(|i| (other.drift.moved[i] - self.drift.moved[i]) as f32);
        (other.eye - self.eye) - Vec3::new(x, 0.0, z)
    }

    /// Whether another moment is so different that its picture must be there at once.
    fn is_other(&self, other: &Self) -> bool {
        let (a, b) = (&self.air, &other.air);
        let light = [
            Vec3::from(a.sun).distance(b.sun.into()) / Vec3::from(a.sun).length().max(1e-3),
            Vec3::from(a.tint).distance(b.tint.into()) / 4.0,
            (a.haze - b.haze).abs() / a.haze.max(1.0),
            // About 2 degrees.
            self.sun.distance(other.sun) * 4.0,
        ];
        self.has_map != other.has_map
            || self.map != other.map
            || self.way_to(other).length() > 3_000.0
            || light.into_iter().any(|by| by > 0.15)
            || change(&self.clouds, &other.clouds) > 0.15
    }
}

/// How much the sky changes from one weather to another, roughly. 1 is much.
fn change(a: &Clouds, b: &Clouds) -> f32 {
    let part = |a: f32, b: f32| (a - b).abs() / a.max(b).max(1.0);
    let high = |of: fn(&HighClouds) -> f32| {
        (of(&a.high) - of(&b.high)).abs() * a.high.coverage.max(b.high.coverage)
    };
    [
        (a.coverage - b.coverage).abs(),
        (a.kind - b.kind).abs(),
        (a.rain - b.rain).abs(),
        part(a.density * 100.0, b.density * 100.0),
        part(a.bottom, b.bottom),
        part(a.thick, b.thick),
        (a.high.coverage - b.high.coverage).abs(),
        high(|high| high.heaps),
        high(|high| high.veil),
        high(|high| high.rows),
        high(|high| high.altitude / 5_000.0),
        high(|high| high.size / 1_000.0),
        high(|high| high.density),
    ]
    .into_iter()
    .fold(0.0, f32::max)
}

/// How high the clouds are that one mostly sees from below, in metres.
pub fn height_of(clouds: &Clouds, has_map: bool) -> f32 {
    let low = clouds.bottom.max(10.0) + clouds.thick.max(50.0) * 0.15;
    if clouds.high.coverage <= 0.0 || has_map {
        return low;
    }
    // With less there are hardly any but the high ones.
    let part = ((clouds.coverage - 0.35) / 0.25).clamp(0.0, 1.0);
    let high = clouds.high.altitude.max(100.0);
    high + (low - high) * part
}

impl Reflection {
    pub fn new(gpu: &Gpu, air: &AirOnGpu, rays: [wgpu::ComputePipeline; 4]) -> Self {
        let device = &gpu.device;
        let buffer = |size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(REFLECT_PASS),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let slots = [
            Slot::Uniform,
            Slot::Flat,
            Slot::Flat,
            Slot::Flat,
            Slot::Flat,
            Slot::FlatOut,
        ];
        let own = draw::layout(gpu, "blended", wgpu::ShaderStages::COMPUTE, &slots);
        let module = gpu.shader("blended", &[&AIR_WGSL[..], &[wgsl!("blend.wgsl")]].concat());
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blended"),
            bind_group_layouts: &[Some(&air.layout), Some(&own)],
            immediate_size: 0,
        });
        let picture = |size| {
            let texture = draw::texture(gpu, REFLECT_PASS, [size, size, 1], FORMAT, 1);
            whole(&texture)
        };
        Self {
            uniform: buffer(size_of::<Uniform>()),
            blend_uniform: buffer(size_of::<Blend>()),
            rays,
            blend: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("blended"),
                layout: Some(&layout),
                module: &module,
                entry_point: Some("blended"),
                compilation_options: Default::default(),
                cache: None,
            }),
            pictures: [(); 3].map(|()| [picture(SkyCover::SIZE), picture(SkyCover::SIZE / 8)]),
            state: Mutex::new(State::default()),
        }
    }

    /// Makes the picture for this frame out of those that are ready, if anything has changed.
    pub fn show(&self, drawing: &Drawing, world: &World, cx: &mut PassContext<'_>) {
        let mut state = self.state.lock().expect("no panic while held");
        let state = &mut *state;
        let Some(view) = View::of_frame(world, cx.size).filter(|_| has_clouds(world)) else {
            *state = State::default();
            return;
        };
        let now = Moment::now(world, &view);
        let is_film = *world.resource::<CloudQuality>() == CloudQuality::Film;
        let is_at_once = match &state.ready {
            None => true,
            Some([_, newer]) => newer.is_other(&now) || is_film && *newer != now,
        };
        state.since = state.since.saturating_add(1);
        if is_at_once {
            state.turn += 1;
            state.since = FRAMES;
            state.making = None;
            state.ready = Some([now.clone(), now.clone()]);
        } else if let Some((moment, ..)) = state.making.take_if(|(.., done)| *done == FRAMES) {
            state.turn += 1;
            state.since = 0;
            let [_, newer] = state.ready.take().expect("the first one was made at once");
            state.ready = Some([newer, moment]);
        }
        let [older, newer] = state.ready.as_ref().expect("made before");
        if *newer != now && state.making.is_none() {
            state.making = Some((now.clone(), values(world, now.eye, TILES), 0));
        }
        if state.shown.as_ref() == Some(&now) && state.since > FRAMES {
            return;
        }

        let blend = Blend {
            to_old: older.way_to(&now).to_array(),
            part: (state.since as f32 / FRAMES as f32).min(1.0),
            to_new: newer.way_to(&now).to_array(),
            height: now.eye.local.y * 0.001,
            clouds: height_of(&now.clouds, now.has_map) * 0.001,
            padding: [0.0; 3],
        };
        let bytes = bytemuck::bytes_of(&blend);
        cx.gpu.queue.write_buffer(&self.blend_uniform, 0, bytes);
        let cover = world.resource::<SkyCover>();
        let [old, new] = [2, 0].map(|i| &self.pictures[(state.turn + i) % 3]);
        let textures = [&old[0], &new[0], &old[1], &new[1], &cover.map];
        let mut resources = vec![self.blend_uniform.as_entire_binding()];
        resources.extend(textures.map(wgpu::BindingResource::TextureView));
        let own = draw::group(cx.gpu, &self.blend.get_bind_group_layout(1), resources);

        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(REFLECT_PASS),
            timestamp_writes: timing,
        });
        // `trace` can set another eye later in the frame, and then that one counts for both. It
        // does not matter to `blend.wgsl`, and there is no such work after a whole picture.
        self.follow(
            (drawing, world, cx.gpu),
            &mut pass,
            now.eye,
            is_at_once.then(|| (values(world, now.eye, 1), new)),
        );
        pass.set_pipeline(&self.blend);
        pass.set_bind_group(1, &own, &[]);
        let count = SkyCover::SIZE.div_ceil(8);
        pass.dispatch_workgroups(count, count, 1);
        cover.changed();
        state.shown = Some(now);
    }

    /// Makes a part of the next picture. It is not for this frame, so this pass can run beside
    /// others: a few long rays leave most of the GPU idle.
    pub fn trace(&self, drawing: &Drawing, world: &World, cx: &mut PassContext<'_>) {
        let mut state = self.state.lock().expect("no panic while held");
        let state = &mut *state;
        let Some((moment, values, done)) = &mut state.making else {
            return;
        };
        // Tiles that follow each other are apart, so all frames have about as much to do.
        let place = (*done * 7) % FRAMES;
        values.offset = [place % TILES, place / TILES];
        *done += 1;
        // The wind has carried the eye of this moment along.
        let drift = world.resource::<CloudDrift>();
        let [x, z] = [0, 1].map(|i| (drift.moved[i] - moment.drift.moved[i]) as f32);
        let eye = moment.eye + Vec3::new(x, 0.0, z);
        let picture = &self.pictures[(state.turn + 1) % 3];
        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(REFLECT_RAYS_PASS),
            timestamp_writes: timing,
        });
        let work = Some((*values, picture));
        self.follow((drawing, world, cx.gpu), &mut pass, eye, work);
    }

    /// Binds the air for an eye, and follows the rays of a picture if there are any.
    fn follow(
        &self,
        (drawing, world, gpu): (&Drawing, &World, &Gpu),
        pass: &mut wgpu::ComputePass<'_>,
        eye: Position,
        work: Option<(Uniform, &[wgpu::TextureView; 2])>,
    ) {
        let overcast = world.resource::<Clouds>().hidden();
        let air = world.resource::<AirOnGpu>();
        pass.set_bind_group(0, air.below(world, gpu, eye, overcast), &[]);
        let Some((values, [light, heights])) = work else {
            return;
        };
        let bytes = bytemuck::bytes_of(&values);
        gpu.queue.write_buffer(&self.uniform, 0, bytes);
        let rays = &self.rays[kind_of_rays(world)];
        let shade = &world.resource::<SunShade>().map;
        let more = [&drawing.lights, shade, light, heights];
        let own = drawing.group_with(world, gpu, &self.uniform, rays, &more);
        pass.set_pipeline(rays);
        pass.set_bind_group(1, &own, &[]);
        let count = SkyCover::SIZE.div_ceil(8 * values.cell);
        pass.dispatch_workgroups(count, count, 1);
    }
}

fn values(world: &World, eye: Position, cell: u32) -> Uniform {
    let mut values = Uniform::new(world, eye);
    values.cell = cell;
    // How wide a texel is at the horizon, in radians.
    values.pixel = 2.0 * DISC_ROOM / SkyCover::SIZE as f32;
    values
}

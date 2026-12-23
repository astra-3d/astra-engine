//! Compares `surf.wgsl` with the surf of the shared crate.

use std::time::Duration;

use ae_gem_water::{Coast, Moment, SHALLOW_WGSL, Sea, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Wgsl, wgpu, wgsl};

use crate::slopes;

/// What `surf.wgsl` needs of the other files, and a question for each place.
const ASKS: Wgsl = Wgsl {
    name: "asks",
    source: "
struct Water { wind: vec2f, surf: f32, surf_number: f32, time: f32, pad_1: f32, pad_2: f32, pad_3: f32 }
struct Question { place: vec2f, towards: vec2f, depth: f32, time: f32, sea: f32, grade: f32 }
const TURN = 6.28318531;
@group(0) @binding(0) var<uniform> water: Water;
@group(0) @binding(1) var<storage, read> questions: array<Question>;
@group(0) @binding(2) var<storage, read_write> answers: array<vec4f>;
@compute @workgroup_size(64)
fn answer(@builtin(global_invocation_id) id: vec3u) {
    let asked = questions[id.x];
    let coast = Coast(asked.depth, asked.time, asked.towards, asked.grade);
    var fronts = fronts_at(coast, asked.place, 0.5);
    let lifted = lift(coast, &fronts, asked.sea, 0.0);
    // A pixel reconstructs the thickness above sand from the packed traits.
    var film = 0.0;
    if coast.depth < 0.5 {
        let shoal = shoal_at(coast);
        var slots: array<vec4f, FRONTS>;
        for (var i = 0; i < FRONTS; i++) {
            let number = last_wave(coast) + 1.0 - f32(i);
            let traits = traits_of(bends_of(asked.place, number, coast.depth), shoal, 0.5);
            slots[slot_of(number)] = unpacked_traits(packed_traits(traits));
        }
        film = surf_at(coast, slots[0], slots[1], slots[2], slots[3], vec3f(1.0, 1.0, 0.0),
            0.06, 0.5, 0.5, asked.sea).film;
    }
    answers[id.x] = vec4f(lifted.height, lifted.aside, lifted.sheet, film);
}
",
};

const COUNT: usize = 4_096;

#[test]
fn shaders_have_the_same_surf() {
    let Some(gpu) = Gpu::for_test() else { return };
    use wgpu::BufferUsages as Usage;
    let buffer = |bytes: &[u8], usage| {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: usage | Usage::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buffer, 0, bytes);
        buffer
    };
    let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
    let types = [
        wgpu::BufferBindingType::Uniform,
        storage(true),
        storage(false),
    ];
    let layout = slopes::layout(&gpu, &types.map(slopes::buffer_type));
    let shallow = Wgsl {
        name: "shallow.wgsl",
        source: SHALLOW_WGSL,
    };
    let module = gpu.shader(
        "surf",
        &[ASKS, shallow, wgsl!("surf.wgsl"), wgsl!("surf_look.wgsl")],
    );
    let pipeline = slopes::compute(&gpu, &module, Some(&layout), "answer");
    let mut most = [0.0_f32; 4];
    let mut broken = 0;
    for (wind, seconds) in [(3.0, 5.0), (7.0, 700.3), (12.0, 1_501.7), (22.0, 3_270.0)] {
        let waves = Waves::of(&Sea {
            wind: [wind * 0.8, wind * 0.6],
            ..Sea::default()
        });
        let surf = waves.surf();
        let moment = Moment::after(Duration::from_secs_f32(seconds));
        // Places from 12 m of depth up to 1.5 m over the water.
        let questions: Vec<[f32; 8]> = (0..COUNT)
            .map(|i| {
                let part = i as f32 / COUNT as f32;
                let depth = 13.5 * part * part * part - 1.5;
                let time = depth * 6.0;
                let towards = Vec2::from_angle(i as f32) * (0.5 + part / 2.0);
                let [x, z] = [
                    i as f32 * 7.3 % 1_024.0 - 512.0,
                    i as f32 * 3.1 % 1_024.0 - 512.0,
                ];
                [
                    x,
                    z,
                    towards.x,
                    towards.y,
                    depth,
                    time,
                    part * 0.2,
                    (i % 21) as f32 * 0.01,
                ]
            })
            .collect();
        let [x, z] = surf.wind;
        let water = [
            x,
            z,
            surf.height,
            surf.number,
            moment.seconds() as f32,
            0.0,
            0.0,
            0.0,
        ];
        let water = buffer(bytemuck::cast_slice(&water), Usage::UNIFORM);
        let asked = buffer(bytemuck::cast_slice(&questions), Usage::STORAGE);
        let answers = buffer(&[0; COUNT * 16], Usage::STORAGE | Usage::COPY_SRC);
        let read = buffer(&[0; COUNT * 16], Usage::MAP_READ);
        let parts = [&water, &asked, &answers].map(|b| b.as_entire_binding());
        let group = slopes::group(&gpu, &layout, &parts);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(COUNT.div_ceil(64) as u32, 1, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&answers, 0, &read, 0, (COUNT * 16) as u64);
        gpu.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = read.get_mapped_range(..).unwrap();
        for (q, a) in questions.iter().zip(bytes.as_chunks::<16>().0) {
            let coast = Coast {
                depth: q[4],
                slope: -Vec2::new(q[2], q[3]).normalize() * q[7],
                time: q[5],
                towards: Vec2::new(q[2], q[3]),
            };
            let place = Position::new(Sector::ORIGIN, Vec3::new(q[0], 0.0, q[1]));
            let here = surf.lift(&coast, place, moment, q[6]);
            let there: [f32; 4] = bytemuck::pod_read_unaligned(a);
            let film = if coast.depth < 0.5 {
                here.height + coast.depth
            } else {
                0.0
            };
            let here = [here.height, here.aside, here.sheet, film];
            for i in 0..4 {
                most[i] = most[i].max((here[i] - there[i]).abs());
            }
            broken += usize::from(here[1] > 0.2);
        }
    }
    println!("{most:?}, {broken} in breaking waves");
    // Half a millimetre, or a few in the steepest fronts.
    assert!(most[0] < 0.004 && most[1] < 0.004, "{most:?}");
    assert!(most[3] < 0.004, "{most:?}");
    assert!(broken > 100, "{broken}");
}

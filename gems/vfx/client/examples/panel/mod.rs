//! Small fixed-size display for the example. One instance per glyph or bar.
use super::{Demo, NAMES};
use ae_gem_vfx_client::VfxStats;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{TONE_PASS, wgpu, wgsl};
use bytemuck::{Pod, Zeroable};
use std::fmt::Write;

const INK: [f32; 4] = [0.003, 0.007, 0.017, 0.92];
const WHITE: [f32; 4] = [0.8, 0.92, 1., 1.];
const BLUE: [f32; 4] = [0.04, 0.81, 0.99, 1.];
const GREY: [f32; 4] = [0.33, 0.47, 0.62, 1.];
const GOLD: [f32; 4] = [1., 0.48, 0.095, 1.];
const LIMIT: usize = 240;

// Five columns, with the lowest bit at the top.
fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'0' => [62, 81, 73, 69, 62],
        b'1' => [0, 66, 127, 64, 0],
        b'2' => [98, 81, 73, 73, 70],
        b'3' => [34, 65, 73, 73, 54],
        b'4' => [24, 20, 18, 127, 16],
        b'5' => [39, 69, 69, 69, 57],
        b'6' => [62, 73, 73, 73, 50],
        b'7' => [1, 113, 9, 5, 3],
        b'8' => [54, 73, 73, 73, 54],
        b'9' => [38, 73, 73, 73, 62],
        b'A' => [126, 9, 9, 9, 126],
        b'B' => [127, 73, 73, 73, 54],
        b'C' => [62, 65, 65, 65, 34],
        b'D' => [127, 65, 65, 65, 62],
        b'E' => [127, 73, 73, 73, 65],
        b'F' => [127, 9, 9, 9, 1],
        b'G' => [62, 65, 73, 73, 122],
        b'H' => [127, 8, 8, 8, 127],
        b'I' => [0, 65, 127, 65, 0],
        b'J' => [32, 64, 65, 63, 1],
        b'K' => [127, 8, 20, 34, 65],
        b'L' => [127, 64, 64, 64, 64],
        b'M' => [127, 2, 12, 2, 127],
        b'N' => [127, 4, 8, 16, 127],
        b'O' => [62, 65, 65, 65, 62],
        b'P' => [127, 9, 9, 9, 6],
        b'Q' => [62, 65, 81, 33, 94],
        b'R' => [127, 9, 25, 41, 70],
        b'S' => [38, 73, 73, 73, 50],
        b'T' => [1, 1, 127, 1, 1],
        b'U' => [63, 64, 64, 64, 63],
        b'V' => [31, 32, 64, 32, 31],
        b'W' => [127, 32, 24, 32, 127],
        b'X' => [99, 20, 8, 20, 99],
        b'Y' => [3, 4, 120, 4, 3],
        b'Z' => [97, 81, 73, 69, 67],
        b'.' => [0, 96, 96, 0, 0],
        b'-' => [8; 5],
        _ => [0; 5],
    }
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod)]
struct Tile {
    rect: [f32; 4],
    color: [f32; 4],
    mask: [u32; 2],
}

struct Panel {
    tiles: [Tile; LIMIT],
    len: usize,
    pos: [f32; 2],
    step: f32,
    ink: [f32; 4],
    scale: [f32; 2],
}

impl Panel {
    fn tile(&mut self, [x, y, w, h]: [f32; 4], color: [f32; 4], mask: [u32; 2]) {
        let [sx, sy] = self.scale;
        self.tiles[self.len] = Tile {
            rect: [x * sx - 1., 1. - y * sy, w * sx, -h * sy],
            color,
            mask,
        };
        self.len += 1;
    }
    fn at(&mut self, x: f32, y: f32, step: f32, ink: [f32; 4]) -> &mut Self {
        self.pos = [x, y];
        self.step = step;
        self.ink = ink;
        self
    }
}

impl Write for Panel {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for c in s.bytes() {
            let [a, b, d, e, f] = glyph(c);
            let [x, y] = self.pos;
            if c != b' ' {
                self.tile(
                    [x, y, self.step * 5., self.step * 7.],
                    self.ink,
                    [u32::from_le_bytes([a, b, d, e]), u32::from(f)],
                );
            }
            self.pos[0] += self.step * 6.;
        }
        Ok(())
    }
}

fn compose(size: [u32; 2], demo: &Demo, stats: &VfxStats) -> Panel {
    let [w, h] = size.map(|v| v.max(1) as f32);
    let scale = (w / 920.)
        .min(h / 320.)
        .floor()
        .max(1.)
        .min(w / 920.)
        .min(h / 320.);
    let (width, height) = ((w / scale).floor(), (h / scale).floor());
    let mut p = Panel {
        tiles: [Tile::zeroed(); LIMIT],
        len: 0,
        pos: [0.; 2],
        step: 1.,
        ink: WHITE,
        scale: [2. * scale / w, 2. * scale / h],
    };
    let bar = [u32::MAX; 2];
    p.tile([20., 20., 240., 52.], INK, bar);
    p.tile([20., 20., 4., 52.], BLUE, bar);
    write!(p.at(38., 30., 1., GREY), "ASTRA VFX    FIRING RANGE").unwrap();
    write!(
        p.at(38., 46., 2., WHITE),
        "0{}  {}",
        demo.mode,
        NAMES[demo.mode]
    )
    .unwrap();
    let right = width - 256.;
    p.tile([right, 20., 236., 172.], INK, bar);
    for (i, (name, n)) in [
        ("RUNNING", stats.running),
        ("POINTS", stats.points),
        ("BOLT PIECES", stats.pieces),
        ("DISPATCHES", stats.dispatches),
        ("REDUCED", stats.reduced),
        ("DROPPED", stats.dropped),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 94. + i as f32 * 15.;
        write!(p.at(right + 16., y, 1., GREY), "{name}").unwrap();
        let ink = if i == 5 && n > 0 { GOLD } else { WHITE };
        write!(p.at(right + 168., y, 1., ink), "{n:>8}").unwrap();
    }
    let [median, p99, worst] = demo.summary;
    if median > 0. {
        write!(
            p.at(right + 16., 33., 2., BLUE),
            "{:.2} MS",
            median.min(9999.)
        )
        .unwrap();
        write!(
            p.at(right + 156., 39., 1., WHITE),
            "{:>5.0} FPS",
            (1000. / median).min(99999.)
        )
        .unwrap();
        write!(
            p.at(right + 16., 62., 1., GREY),
            "P99 {:>7.2}   MAX {:>7.2} MS",
            p99.min(9999.),
            worst.min(9999.)
        )
        .unwrap();
    } else {
        let status = if demo.previous.is_none() {
            "FIXED TIME"
        } else {
            "SAMPLING"
        };
        write!(p.at(right + 16., 33., 2., BLUE), "{status}").unwrap();
        write!(p.at(right + 16., 62., 1., GREY), "MEDIAN   P99   MAX").unwrap();
    }
    p.tile([right + 16., 81., 202., 1.], [0.08, 0.14, 0.19, 1.], bar);
    let left = ((width - 868.) * 0.5).floor();
    for (i, name) in NAMES.iter().enumerate() {
        let x = left + i as f32 * 124.;
        let y = height - 68.;
        let active = i == demo.mode;
        p.tile([x, y, 118., 40.], if active { BLUE } else { INK }, bar);
        write!(
            p.at(x + 10., y + 13., 2., if active { INK } else { BLUE }),
            "{i}"
        )
        .unwrap();
        write!(
            p.at(x + 34., y + 13., 2., if active { INK } else { WHITE }),
            "{name}"
        )
        .unwrap();
    }
    p
}

pub(super) fn install(gpu: Res<Gpu>, mut graph: ResMut<RenderGraph>) {
    let code = gpu.shader("range display", &[wgsl!("panel.wgsl")]);
    let screen = graph.screen();
    let pipeline = gpu
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("range display"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &code,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Tile>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Uint32x2],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &code,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: graph.screen_format(),
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("range letters"),
        size: size_of::<[Tile; LIMIT]>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    graph.add(
        Pass::new("range display")
            .writes(screen)
            .after(TONE_PASS)
            .run(move |world, cx| {
                let p = compose(
                    cx.size,
                    world.resource::<Demo>(),
                    world.resource::<VfxStats>(),
                );
                cx.gpu
                    .queue
                    .write_buffer(&buffer, 0, bytemuck::cast_slice(&p.tiles[..p.len]));
                let view = cx.view(screen).clone();
                let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("range display"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..p.len as u32);
            }),
    );
}

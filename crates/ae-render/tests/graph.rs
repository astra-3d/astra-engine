//! The render graph on a real device.

use ae_ecs::prelude::*;
use ae_render::{Gpu, Pass, PassContext, Picture, RenderGraph, TextureDescription, wgpu};

fn clear(cx: &mut PassContext<'_>, target: ae_render::TextureId, color: wgpu::Color) {
    let view = cx.view(target).clone();
    cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

#[test]
fn passes_draw_in_order_and_follow_a_resize() {
    let Some(gpu) = Gpu::for_test() else { return };
    let world = World::new();
    let mut graph = RenderGraph::new(Picture::FORMAT);
    let screen = graph.screen();
    let between = graph.texture(
        "between",
        TextureDescription {
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        },
    );
    // Added in the wrong order on purpose.
    graph
        .add(
            Pass::new("last")
                .reads(between)
                .writes(screen)
                .after("first")
                .run(move |_, cx| clear(cx, screen, wgpu::Color::GREEN)),
        )
        .add(
            Pass::new("first")
                .writes(screen)
                .run(move |_, cx| clear(cx, screen, wgpu::Color::RED)),
        )
        .add(
            Pass::new("between")
                .writes(between)
                .run(move |_, cx| clear(cx, between, wgpu::Color::BLUE)),
        );
    // An odd width needs padded rows when it is read back.
    for size in [[7, 5], [64, 3]] {
        let picture = Picture::draw(&mut graph, &world, &gpu, size);
        assert_eq!(picture.pixels.len(), (size[0] * size[1]) as usize);
        assert!(picture.pixels.iter().all(|p| *p == [0, 255, 0, 255]));
    }
}

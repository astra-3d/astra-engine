//! Shows the render graph in the main window.

use ae_app::{App, AppExit, ExitRequest, Gem, GemInfo, Render, gem_info};
use ae_core::log;
use ae_ecs::prelude::*;
use ae_platform::{MainWindow, WindowGem};
use ae_render::{
    Gpu, Pass, RenderGraph, RenderSet, RenderStartup, SceneGem, Screen, WindowSurface, wgpu,
};

/// The window and the renderer of a client.
///
/// It draws entities with a [`MeshInstance`](ae_render::MeshInstance), seen by the entity with
/// a [`Camera`](ae_render::Camera).
///
/// Other gems add their passes in the [`RenderStartup`] schedule.
#[derive(Clone, Debug, Default)]
pub struct ClientGem {
    /// The main window.
    pub window: WindowGem,
}

impl ClientGem {
    /// The name of the pass that clears the screen, before anything else draws to it.
    pub const CLEAR_PASS: &'static str = "clear";
}

impl Gem for ClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        self.window.build(app);
        ae_render::configure(app);
        SceneGem.build(app);
        app.add_systems(
            Render,
            (
                start
                    .in_set(RenderSet::Start)
                    .run_if(not(resource_exists::<Gpu>)),
                measure.after(RenderSet::Start).before(RenderSet::Prepare),
                draw.in_set(RenderSet::Draw),
            ),
        );
    }
}

fn start(world: &mut World) {
    let window = world.resource::<MainWindow>().handle().clone();
    let (gpu, surface) = match WindowSurface::open(window) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("error: {error}");
            world.resource_mut::<ExitRequest>().exit(AppExit::ERROR);
            return;
        }
    };
    log::info!(gpu = gpu.summary(), "renderer started");
    let mut graph = RenderGraph::new(surface.format());
    let screen = graph.screen();
    graph.add(
        Pass::new(ClientGem::CLEAR_PASS)
            .writes(screen)
            .run(move |_, cx| {
                let view = cx.view(screen).clone();
                cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(ClientGem::CLEAR_PASS),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.01,
                                g: 0.012,
                                b: 0.016,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }),
    );
    world.insert_resource(gpu);
    world.insert_resource(surface);
    world.insert_resource(graph);
    world.run_schedule(RenderStartup);
}

fn measure(window: Option<Res<MainWindow>>, mut screen: ResMut<Screen>) {
    if let Some(window) = window {
        screen.set_if_neq(Screen::of(window.size()));
    }
}

fn draw(world: &mut World) {
    let size = world.resource::<MainWindow>().size();
    let gpu = world.resource::<Gpu>().clone();
    let frame = world.resource_mut::<WindowSurface>().frame(&gpu, size);
    let Some(frame) = frame else { return };
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    // Taken out for a moment, because its passes read the world.
    let recorded = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        graph.record(world, &gpu, &mut encoder, &frame.view, frame.size)
    });
    if let Err(error) = recorded {
        eprintln!("error: {error}");
        world.resource_mut::<ExitRequest>().exit(AppExit::ERROR);
        return;
    }
    gpu.queue.submit([encoder.finish()]);
    world.resource::<MainWindow>().handle().pre_present_notify();
    frame.present(&gpu);
    world.resource_mut::<MainWindow>().mark_presented();
}

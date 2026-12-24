//! The passes that cull and draw the scene.

use ae_app::{App, FixedLast, FrameTime, Gem, GemInfo, Render, gem_info};
use ae_ecs::prelude::*;
use ae_look::{Elsewhere, Remember};
use ae_world::{Sector, Settle, Transform, WorldGem};

use super::regolith::{REGOLITH_PASS, Regolith, RegolithStats, Shows};
use super::sync::{self, Instances};
use super::{LIGHT_WGSL, SCENE_WGSL, Scene, SceneBuffers, Smooth, smooth};
use crate::lights::{self, Lamps};
use crate::{
    Camera, Gpu, LIGHTS_WGSL, LocalLights, Look, NO_LIGHTS_WGSL, Pass, RenderGraph, RenderSet,
    RenderStartup, SHADE_WGSL, Sun, SunShade, TextureDescription, View, tone, wgsl,
};

/// The name of the pass that draws solid surfaces.
pub const OPAQUE_PASS: &str = "opaque";

/// The name of the texture with the light of the scene, before exposure and tone mapping. The
/// opaque pass clears it, and alpha is 0 where nothing is drawn. Everything that belongs to
/// the scene is drawn into it, and not to the screen.
pub const COLOR_TEXTURE: &str = "color";

/// The format of the [`COLOR_TEXTURE`]. Light can be much brighter than 1 in it.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The name of the depth texture. It holds 1 close by and 0 at infinity, and the opaque
/// pass clears it. A pass that draws more solid surfaces runs after that one and loads it.
pub const DEPTH_TEXTURE: &str = "depth";

/// The part of [`RenderStartup`] that adds the passes and the depth texture of the scene.
/// What looks for them in the graph runs after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SceneStartup;

/// The name of the pass before all others that draw, in which the GPU finds what is visible.
/// It also chooses the [`LocalLights`].
pub const CULL_PASS: &str = "cull";

/// Draws entities that have a [`MeshInstance`](super::MeshInstance), seen by the entity
/// with a [`Camera`], in the light of the [`Sun`] and of all entities with a
/// [`PointLight`](crate::PointLight) or a [`SpotLight`](crate::SpotLight).
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneGem;

impl Gem for SceneGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        WorldGem.build(app);
        app.init_resource::<Scene>()
            .init_resource::<Sun>()
            .init_resource::<Look>()
            .init_resource::<Instances>()
            .init_resource::<Lamps>()
            .init_resource::<Shows>()
            .init_resource::<RegolithStats>()
            .init_resource::<ae_look::Watching>()
            .add_systems(RenderStartup, add_passes.in_set(SceneStartup))
            .add_systems(
                Render,
                (sync::sync, lights::sync, smooth::show, sync::watch, send)
                    .chain()
                    .in_set(RenderSet::Prepare),
            );
        app.add_systems(FixedLast, smooth::remember.in_set(Remember).after(Settle));
        app.world_mut().add_observer(sync::forget);
        app.world_mut().add_observer(super::pose::forget);
        app.world_mut().add_observer(sync::hide);
        app.world_mut().add_observer(sync::unhide);
        app.world_mut().add_observer(lights::forget_point);
        app.world_mut().add_observer(lights::forget_spot);
        app.world_mut().register_component::<Smooth>();
    }
}

fn send(
    gpu: Res<Gpu>,
    mut scene: ResMut<Scene>,
    mut buffers: ResMut<SceneBuffers>,
    mut stats: ResMut<RegolithStats>,
) {
    buffers.update(&gpu, &mut scene);
    stats.set_if_neq(buffers.regolith_stats());
}

type Seen = (
    Entity,
    &'static Camera,
    &'static Sector,
    &'static Transform,
    Option<&'static Smooth>,
);

impl View {
    /// The view that the scene is drawn with in this frame, or none without a camera. Every
    /// pass that draws into the scene uses it, so that all of them agree.
    pub fn of_frame(world: &World, size: [u32; 2]) -> Option<Self> {
        let mut cameras = world.try_query::<Seen>()?;
        let (entity, camera, &sector, &transform, smooth) = cameras.iter(world).next()?;
        // Not in the query, which would find nothing at all in a game without films.
        let other = world.get::<Elsewhere>(entity);
        let fraction = world.resource::<FrameTime>().fraction;
        let now = (sector, transform);
        let (sector, transform) = smooth.map_or(now, |smooth| smooth.seen(now, fraction));
        let (camera, sector, transform) = other.map_or((camera, sector, transform), |other| {
            (&other.camera, other.sector, other.transform)
        });
        let sun = world.resource::<Sun>();
        let view = Self::new(camera, (sector, &transform), sun, size);
        let shade = world.get_resource::<SunShade>();
        Some(shade.map_or(view, |shade| view.with_shade(shade)))
    }
}

fn add_passes(mut commands: Commands, gpu: Res<Gpu>, mut graph: ResMut<RenderGraph>) {
    let shade = SunShade::new(&gpu);
    let buffers = SceneBuffers::new(&gpu, &shade);
    let lights = LocalLights::new(&gpu);
    // Copied by what one can look through, such as water.
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_SRC;
    let color = graph.texture(
        COLOR_TEXTURE,
        TextureDescription {
            format: COLOR_FORMAT,
            usage,
        },
    );
    let depth = graph.texture(
        DEPTH_TEXTURE,
        TextureDescription {
            format: wgpu::TextureFormat::Depth32Float,
            usage,
        },
    );
    // Without and with lamps, and without light: for meshes, and for Regolith ones.
    let [plain, with_lamps] =
        [None, Some(&lights)].map(|l| pipelines(&gpu, &buffers, l, "fragment"));
    let shown = pipelines(&gpu, &buffers, None, "shown");
    graph.add(
        Pass::new(CULL_PASS)
            .before(OPAQUE_PASS)
            .always()
            .run(|world, cx| {
                if let Some(view) = View::of_frame(world, cx.size) {
                    let lamps = world.resource::<Lamps>();
                    let lights = world.resource::<LocalLights>();
                    lights.prepare(cx.gpu, lamps, &view, cx.size);
                    let buffers = world.resource::<SceneBuffers>();
                    buffers.set_view(cx.gpu, &view);
                    let timing = cx.compute_timing();
                    buffers.cull(cx.encoder, timing);
                }
            }),
    );
    graph.add(
        Pass::new(REGOLITH_PASS)
            .after(CULL_PASS)
            .before(OPAQUE_PASS)
            .always()
            .run(|world, cx| {
                let buffers = world.resource::<SceneBuffers>();
                if !buffers.has_regolith() {
                    return;
                }
                if let Some(view) = View::of_frame(world, cx.size) {
                    let how = (&view, cx.size, *world.resource::<Shows>());
                    let timing = cx.compute_timing();
                    buffers.place_regolith(cx.gpu, cx.encoder, timing, how);
                }
            }),
    );
    graph.add(
        Pass::new(OPAQUE_PASS)
            .writes(color)
            .writes(depth)
            .run(move |world, cx| {
                let (color, depth) = (cx.view(color).clone(), cx.view(depth).clone());
                let timing = cx.timing();
                let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(OPAQUE_PASS),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: timing,
                    ..Default::default()
                });
                let lights = world.resource::<LocalLights>();
                let [meshes, regolith] = if *world.resource::<Shows>() != Shows::Light {
                    &shown
                } else if lights.count() > 0 {
                    pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
                    &with_lamps
                } else {
                    &plain
                };
                pass.set_pipeline(meshes);
                let buffers = world.resource::<SceneBuffers>();
                buffers.draw(&mut pass);
                buffers.draw_regolith(&mut pass, regolith);
            }),
    );
    tone::add_pass(&gpu, &mut graph);
    commands.insert_resource(buffers);
    commands.insert_resource(shade);
    commands.insert_resource(lights);
}

/// For meshes, and for Regolith ones.
fn pipelines(
    gpu: &Gpu,
    buffers: &SceneBuffers,
    lights: Option<&LocalLights>,
    fragment: &str,
) -> [wgpu::RenderPipeline; 2] {
    let module = gpu.shader(
        OPAQUE_PASS,
        &[
            SCENE_WGSL,
            SHADE_WGSL,
            LIGHT_WGSL,
            lights.map_or(NO_LIGHTS_WGSL, |_| LIGHTS_WGSL),
            wgsl!("opaque.wgsl"),
        ],
    );
    let [scene, textures] = buffers.draw_layouts();
    let groups = [
        Some(scene),
        Some(textures),
        None,
        lights.map(LocalLights::layout),
    ];
    let used = if lights.is_some() { 4 } else { 2 };
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(OPAQUE_PASS),
            bind_group_layouts: &groups[..used],
            immediate_size: 0,
        });
    let meshes = SceneBuffers::VERTEX_BUFFERS.map(Some);
    let regolith = [Some(Regolith::VERTEX_BUFFER)];
    let kinds: [(_, &[_]); 2] = [("vertex", &meshes), ("placed_vertex", &regolith)];
    kinds.map(|(vertex, vertex_buffers)| {
        gpu.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(OPAQUE_PASS),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: vertex_buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
    })
}

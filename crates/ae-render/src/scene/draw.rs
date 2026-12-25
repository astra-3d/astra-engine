//! The passes that cull and draw the scene.

use std::time::Duration;

use ae_app::{App, FixedLast, FrameTime, Gem, GemInfo, Render, gem_info};
use ae_ecs::prelude::*;
use ae_look::{Elsewhere, Remember};
use ae_world::{Sector, Settle, Transform, WorldGem};

use super::kinds::Kinds;
use super::regolith::{REGOLITH_PASS, RegolithStats, Shows};
use super::sync::{self, Instances};
use super::veil::{self, Veils};
use super::{Scene, SceneBuffers, Smooth, smooth};
use crate::lights::{self, Lamps};
use crate::shadow::{self, Turns};
use crate::{
    Camera, Gpu, LocalLights, Look, Pass, RenderGraph, RenderSet, RenderStartup, Screen, Sun,
    SunShade, SunShadow, Surroundings, TextureDescription, View, tone,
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

/// The name of the pass that draws what is left of the solid surfaces: that of
/// [`Detail::Regolith`](super::Detail::Regolith) meshes which was hidden in the last picture and is
/// not any more. A gem that draws the ground or other large things runs between
/// [`OPAQUE_PASS`] and this one, so that nothing is done for what they hide.
pub const REST_PASS: &str = "opaque rest";

/// The name of the pass that draws the [`SunShadow`]. What gives entities a pose runs before it.
pub const SHADOW_PASS: &str = "shadow";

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
            .init_resource::<SceneTime>()
            .init_resource::<RegolithStats>()
            .init_resource::<ae_look::Watching>()
            .add_systems(RenderStartup, add_passes.in_set(SceneStartup))
            .add_systems(
                Render,
                (
                    pass_time,
                    sync::sync,
                    lights::sync,
                    smooth::show,
                    sync::watch,
                    send,
                )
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
    (mut kinds, waits): (ResMut<Kinds>, Option<Res<WaitsForKinds>>),
    screen: Option<Res<Screen>>,
) {
    kinds.update(&scene, waits.is_some());
    let size = screen.map_or([0; 2], |screen| screen.size);
    buffers.update(&gpu, &mut scene, (waits.is_some(), size));
    stats.set_if_neq(buffers.regolith_stats());
}

/// While this is there, each frame waits until the shaders of all kinds of materials are ready, and
/// until all detail of [`Detail::Regolith`](super::Detail::Regolith) meshes is there that earlier
/// frames have asked for. For tests and single pictures.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WaitsForKinds;

/// How long the scene has been shown, which materials that move go by. It stands still while the
/// game does.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneTime {
    /// It can be set, to show a certain moment.
    pub now: Duration,
    frame: u64,
}

fn pass_time(mut time: ResMut<SceneTime>, frame: Res<FrameTime>) {
    // Once for each frame, also if several pictures are taken of it.
    if time.frame != frame.frame {
        time.frame = frame.frame;
        time.now += frame.delta;
    }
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
        let mut view = Self::new(camera, (sector, &transform), sun, size);
        if let Some(time) = world.get_resource::<SceneTime>() {
            view.uniform.time = time.now.as_secs_f32();
        }
        if let Some(shade) = world.get_resource::<SunShade>() {
            view = view.with_shade(shade);
        }
        if let Some(around) = world.get_resource::<Surroundings>() {
            view = view.with_surroundings(around);
        }
        Some(view)
    }
}

/// Draws the solid things of a turn, see `far.rs`.
fn draw(
    world: &World,
    pass: &mut wgpu::RenderPass<'_>,
    shown: &[wgpu::RenderPipeline; 3],
    turn: usize,
) {
    let buffers = world.resource::<SceneBuffers>();
    if *world.resource::<Shows>() != Shows::Light {
        buffers.draw_shown(pass, turn, shown);
        return;
    }
    let lights = world.resource::<LocalLights>();
    let has_lamps = lights.count() > 0;
    if has_lamps {
        pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
    }
    let kinds = world.resource::<Kinds>();
    buffers.draw_kinds(pass, turn..turn + 1, |kind| {
        let lit = kinds.lit(kind);
        let is_solid = lit.veil.is_none() && !lit.is_decal;
        is_solid.then_some(if has_lamps {
            &lit.with_lamps
        } else {
            &lit.plain
        })
    });
}

/// Draws the levels of the shadows that are due.
fn cast(world: &World, cx: &mut crate::PassContext<'_>, turns: &Turns) {
    let shadow = world.resource::<SunShadow>();
    let Some(view) = View::of_frame(world, cx.size) else {
        return;
    };
    let camera = view.position();
    if !shadow.is_on || view.uniform.sun_color == [0.0; 3] {
        turns.forget();
        shadow.send(cx.gpu, turns, camera);
        return;
    }
    let buffers = world.resource::<SceneBuffers>();
    let kinds = world.resource::<Kinds>();
    let all = world.contains_resource::<WaitsForKinds>();
    let sun = view.uniform.sun_direction;
    let rays = view.rays();
    let below = rays.corner + rays.down;
    let corners = [
        rays.corner,
        rays.corner + rays.across,
        below + rays.across,
        below,
    ];
    let due = turns.next((camera, &corners), sun, buffers.changes(&view), all);
    let timing = if due.is_empty() {
        None
    } else {
        cx.compute_timing()
    };
    for (n, (i, level)) in due.iter().enumerate() {
        let mut from_sun = view;
        from_sun.uniform.view_projection = level.view_projection;
        from_sun.uniform.planes = level.planes;
        let begin = timing.as_ref().filter(|_| n == 0);
        let begin = begin.map(|timing| wgpu::ComputePassTimestampWrites {
            end_of_pass_write_index: None,
            ..timing.clone()
        });
        let end = timing.as_ref().filter(|_| n + 1 == due.len());
        let end = end.map(|timing| wgpu::RenderPassTimestampWrites {
            query_set: timing.query_set,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: timing.end_of_pass_write_index,
        });
        // What is off by a texel is lost in the soft edge, which is three wide.
        let how = (&from_sun, *i, shadow::texel(*i));
        buffers.find_casts(cx.gpu, cx.encoder, begin, how);
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(SHADOW_PASS),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &shadow.levels[*i],
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: end,
            ..Default::default()
        });
        buffers.draw_casts(&mut pass, *i, |kind| kinds.casts(kind));
    }
    shadow.send(cx.gpu, turns, camera);
}

fn add_passes(mut commands: Commands, gpu: Res<Gpu>, mut graph: ResMut<RenderGraph>) {
    let shade = SunShade::new(&gpu);
    let shadow = SunShadow::new(&gpu);
    let around = Surroundings::new(&gpu);
    let buffers = SceneBuffers::new(&gpu, &shade, &shadow, &around);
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
    let veils = Veils::new(&gpu, &around);
    let kinds = Kinds::new(&gpu, &buffers, &lights, &veils);
    let shown = kinds.shown();
    let shown_first = shown.clone();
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
    let turns = Turns::default();
    graph.add(
        Pass::new(SHADOW_PASS)
            .after(CULL_PASS)
            .before(REGOLITH_PASS)
            .always()
            .run(move |world, cx| cast(world, cx, &turns)),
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
                    buffers.place_regolith(cx.gpu, cx.encoder, timing, how, 0);
                }
            }),
    );
    graph.add(
        Pass::new(OPAQUE_PASS)
            .writes(color)
            .writes(depth)
            .run(move |world, cx| {
                let (color, depth) = (cx.view(color).clone(), cx.view(depth).clone());
                let shown = &shown_first;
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
                draw(world, &mut pass, shown, 0);
            }),
    );
    graph.add(
        Pass::new(REST_PASS)
            .writes(color)
            .writes(depth)
            .after(OPAQUE_PASS)
            .run(move |world, cx| {
                let buffers = world.resource::<SceneBuffers>();
                if !buffers.has_regolith() {
                    return;
                }
                let Some(view) = View::of_frame(world, cx.size) else {
                    return;
                };
                let (color, depth) = (cx.view(color).clone(), cx.view(depth).clone());
                let begin = cx.compute_timing();
                let end = begin.as_ref().map(|begin| wgpu::RenderPassTimestampWrites {
                    query_set: begin.query_set,
                    beginning_of_pass_write_index: None,
                    end_of_pass_write_index: begin.end_of_pass_write_index,
                });
                let begin = begin.map(|begin| wgpu::ComputePassTimestampWrites {
                    end_of_pass_write_index: None,
                    ..begin
                });
                let what = (&view, cx.size);
                buffers.far().make(cx.gpu, cx.encoder, begin, &depth, what);
                let how = (&view, cx.size, *world.resource::<Shows>());
                buffers.place_regolith(cx.gpu, cx.encoder, None, how, 1);
                let load = wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                };
                let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(REST_PASS),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: load,
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: end,
                    ..Default::default()
                });
                draw(world, &mut pass, &shown, 1);
            }),
    );
    veil::add_pass(&mut graph);
    tone::add_pass(&gpu, &mut graph);
    commands.insert_resource(veils);
    commands.insert_resource(buffers);
    commands.insert_resource(kinds);
    commands.insert_resource(shade);
    commands.insert_resource(shadow);
    commands.insert_resource(around);
    commands.insert_resource(lights);
}

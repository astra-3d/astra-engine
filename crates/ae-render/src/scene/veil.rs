//! See-through surfaces: glass, holograms, flames.
//!
//! They need no order. `veil.wgsl` tells how each finds out what is in front of it. So the GPU
//! draws all of one kind at once, as with solid ones, and nothing jumps when two of them change
//! places.

use std::sync::{Arc, Mutex, PoisonError};

use ae_ecs::prelude::*;

use super::draw::{COLOR_FORMAT, REST_PASS};
use super::far::TURNS;
use super::kinds::{Kinds, Lit};
use super::regolith::Shows;
use super::{COLOR_TEXTURE, DEPTH_TEXTURE, SceneBuffers};
use crate::{
    Gpu, LocalLights, Pass, PassContext, RenderGraph, Surroundings, TONE_PASS, TargetId, Wgsl, wgsl,
};

/// The name of the pass that draws see-through surfaces. What belongs behind them, such as the sky,
/// runs before it.
pub const SEE_THROUGH_PASS: &str = "see-through";

pub(super) const VEIL_WGSL: Wgsl = wgsl!("veil.wgsl");

/// The name of the pass that draws what lies on solid things, such as stains. All that is solid is
/// drawn before it, and the sky and the haze after it.
pub const DECAL_PASS: &str = "decals";

/// `veil_left_at(pixel, depth) -> vec3f` tells how much light from some depth gets through see-through
/// surfaces. For passes after [`SEE_THROUGH_PASS`] that draw something that stands between them,
/// such as sparks. It needs the bind group [`Veils::group`].
pub const VEILS_WGSL: [Wgsl; 2] = [VEIL_WGSL, wgsl!("veil_seen.wgsl")];

/// The first has the nearest and the farthest, the second how much light is lost on the way.
const ENDS: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const SUMS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// So many smaller versions of the picture behind, for blurring.
const VERSIONS: u32 = 7;

#[derive(Clone)]
struct Textures {
    size: [u32; 2],
    picture: wgpu::TextureView,
    versions: Vec<wgpu::TextureView>,
    ends: wgpu::TextureView,
    sums: wgpu::TextureView,
    through: wgpu::TextureView,
    bent: wgpu::TextureView,
    light: wgpu::TextureView,
}

impl Textures {
    fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let versions = VERSIONS.min(size[0].max(size[1]).ilog2() + 1);
        let texture = |label, format, mip_level_count| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let view = |label, format| texture(label, format, 1).create_view(&Default::default());
        let picture = texture("behind", COLOR_FORMAT, versions);
        let version = |level| {
            picture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        Self {
            size,
            picture: picture.create_view(&Default::default()),
            versions: (0..versions).map(version).collect(),
            ends: view("veil ends", ENDS),
            sums: view("veil sums", SUMS),
            through: view("veil through", SUMS),
            bent: view("veil bent", SUMS),
            light: view("veil light", COLOR_FORMAT),
        }
    }
}

/// What see-through surfaces are drawn with. The textures are only there while something needs
/// them.
#[derive(Resource, Clone)]
pub struct Veils {
    own: wgpu::BindGroupLayout,
    /// For other passes.
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    half: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    /// For the haze in front of them.
    around: Surroundings,
    /// Where nothing is see-through.
    none: Textures,
    now: Arc<Mutex<Option<Textures>>>,
}

impl Veils {
    pub(super) fn new(gpu: &Gpu, around: &Surroundings) -> Self {
        let device = &gpu.device;
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let plain = wgpu::TextureSampleType::Float { filterable: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(SEE_THROUGH_PASS),
            entries: &[
                texture(0, wgpu::TextureSampleType::Depth),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(3, plain),
                texture(4, plain),
                texture(5, plain),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    ..texture(6, plain)
                },
            ],
        });
        let seen = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veils"),
            entries: &[texture(0, plain), texture(1, plain), texture(2, plain)],
        });
        let shader = gpu.shader(
            SEE_THROUGH_PASS,
            &[wgsl!("blur.wgsl"), wgsl!("veil_show.wgsl")],
        );
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            own: layout,
            layout: seen,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("behind"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            half: pipeline("half_size"),
            show: pipeline("show"),
            around: around.clone(),
            // New textures are 0, which means that there are none.
            none: Textures::new(gpu, [1, 1]),
            now: Arc::default(),
        }
    }

    /// The place of [`group`](Self::group) in the layouts of pipelines.
    pub const GROUP: u32 = 2;

    pub(super) fn own_layout(&self) -> &wgpu::BindGroupLayout {
        &self.own
    }

    /// The layout of [`group`](Self::group).
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// What [`VEILS_WGSL`] reads, in this frame. Without `is_behind` it is as if there were no
    /// see-through surfaces, for a pass before them.
    pub fn group(&self, gpu: &Gpu, is_behind: bool) -> wgpu::BindGroup {
        use wgpu::BindingResource::TextureView;
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        let textures = now.as_ref().filter(|_| is_behind).unwrap_or(&self.none);
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veils"),
            layout: &self.layout,
            entries: &entries([
                TextureView(&textures.ends),
                TextureView(&textures.sums),
                TextureView(&textures.through),
            ]),
        })
    }

    fn textures_for(&self, gpu: &Gpu, size: [u32; 2]) -> Textures {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        match &*now {
            Some(textures) if textures.size == size => textures.clone(),
            _ => now.insert(Textures::new(gpu, size)).clone(),
        }
    }

    fn forget(&self) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn own_group(
        &self,
        gpu: &Gpu,
        depth: &wgpu::TextureView,
        [picture, ends, sums, through]: [&wgpu::TextureView; 4],
    ) -> wgpu::BindGroup {
        use wgpu::BindingResource::{Sampler, TextureView};
        let [_, haze] = self.around.views();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(SEE_THROUGH_PASS),
            layout: &self.own,
            entries: &entries([
                TextureView(depth),
                TextureView(picture),
                Sampler(&self.sampler),
                TextureView(ends),
                TextureView(sums),
                TextureView(through),
                TextureView(&haze),
            ]),
        })
    }

    /// Copies the picture and makes its smaller versions.
    fn copy(&self, cx: &mut PassContext<'_>, color: &wgpu::TextureView, to: &Textures) {
        cx.encoder.copy_texture_to_texture(
            color.texture().as_image_copy(),
            to.picture.texture().as_image_copy(),
            wgpu::Extent3d {
                width: to.size[0],
                height: to.size[1],
                depth_or_array_layers: 1,
            },
        );
        for pair in to.versions.windows(2) {
            use wgpu::BindingResource::{Sampler, TextureView};
            let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("behind"),
                layout: &self.half.get_bind_group_layout(0),
                entries: &[
                    super::buffers::entry(1, TextureView(&pair[0])),
                    super::buffers::entry(2, Sampler(&self.sampler)),
                ],
            });
            let targets = [target(&pair[1], Some(0.0))];
            let mut pass = begin(cx, &targets, None, None);
            pass.set_pipeline(&self.half);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw_decals(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        let buffers = world.resource::<SceneBuffers>();
        let kinds = world.resource::<Kinds>();
        let is_there = buffers.uses(|kind| kinds.lit(kind).is_decal);
        if !is_there || *world.resource::<Shows>() != Shows::Light {
            return;
        }
        let lights = world.resource::<LocalLights>();
        let has_lamps = lights.count() > 0;
        let none = &self.none;
        let textures = [&none.picture, &none.ends, &none.sums, &none.through];
        let group = self.own_group(cx.gpu, depth, textures);
        let targets = [target(color, None)];
        let timing = cx.timing();
        let mut pass = begin(cx, &targets, Some(depth), timing);
        pass.set_bind_group(2, &group, &[]);
        if has_lamps {
            pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
        }
        buffers.draw_kinds(&mut pass, 0..TURNS, |kind| {
            let lit = kinds.lit(kind);
            lit.is_decal.then_some(if has_lamps {
                &lit.with_lamps
            } else {
                &lit.plain
            })
        });
    }

    fn draw(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        let buffers = world.resource::<SceneBuffers>();
        let kinds = world.resource::<Kinds>();
        let is_there = buffers.uses(|kind| kinds.lit(kind).veil.is_some());
        let has_mirrors = buffers.uses(|kind| kinds.lit(kind).mirrored.is_some());
        if !(is_there || has_mirrors) || *world.resource::<Shows>() != Shows::Light {
            self.forget();
            return;
        }
        let to = self.textures_for(cx.gpu, cx.size);
        let timing = cx.timing();
        let first = timing.clone().map(|t| wgpu::RenderPassTimestampWrites {
            end_of_pass_write_index: None,
            ..t
        });
        let last = timing.map(|t| wgpu::RenderPassTimestampWrites {
            beginning_of_pass_write_index: None,
            ..t
        });
        let none = &self.none;
        let before = self.own_group(
            cx.gpu,
            depth,
            [&to.picture, &none.ends, &none.sums, &none.through],
        );
        let with_ends = self.own_group(
            cx.gpu,
            depth,
            [&to.picture, &to.ends, &none.sums, &none.through],
        );
        let with_all = self.own_group(
            cx.gpu,
            depth,
            [&to.picture, &to.ends, &to.sums, &to.through],
        );
        if has_mirrors {
            self.copy(cx, color, &to);
            let targets = [target(color, None)];
            let end = if is_there { None } else { last.clone() };
            let timing = match (first.clone(), end) {
                (Some(first), Some(end)) => Some(wgpu::RenderPassTimestampWrites {
                    end_of_pass_write_index: end.end_of_pass_write_index,
                    ..first
                }),
                (first, _) => first,
            };
            let mut pass = begin(cx, &targets, Some(depth), timing);
            pass.set_bind_group(2, &before, &[]);
            buffers.draw_kinds(&mut pass, 0..TURNS, |kind| {
                kinds.lit(kind).mirrored.as_ref()
            });
        }
        if !is_there {
            return;
        }
        let first = first.filter(|_| !has_mirrors);
        let lights = world.resource::<LocalLights>();
        let has_lamps = lights.count() > 0;
        {
            // Nothing is there, however near or far.
            let mut targets = [target(&to.ends, Some(-65_504.0))];
            if let Some(ends) = &mut targets[0] {
                ends.ops.load = wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.0,
                    g: -65_504.0,
                    b: 0.0,
                    a: 0.0,
                });
            }
            let mut pass = begin(cx, &targets, Some(depth), first);
            pass.set_bind_group(2, &before, &[]);
            buffers.draw_kinds(&mut pass, 0..TURNS, |kind| {
                Some(&kinds.lit(kind).veil.as_ref()?[0])
            });
        }
        self.copy(cx, color, &to);
        {
            let targets = [
                target(&to.sums, Some(0.0)),
                target(&to.through, Some(1.0)),
                target(&to.bent, Some(0.0)),
            ];
            let mut pass = begin(cx, &targets, Some(depth), None);
            pass.set_bind_group(2, &with_ends, &[]);
            buffers.draw_kinds(&mut pass, 0..TURNS, |kind| {
                Some(&kinds.lit(kind).veil.as_ref()?[1])
            });
        }
        {
            let targets = [target(&to.light, Some(0.0))];
            let mut pass = begin(cx, &targets, Some(depth), None);
            pass.set_bind_group(2, &with_all, &[]);
            if has_lamps {
                pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
            }
            buffers.draw_kinds(&mut pass, 0..TURNS, |kind| {
                let lit: &Lit = kinds.lit(kind);
                lit.veil.as_ref()?;
                Some(if has_lamps {
                    &lit.with_lamps
                } else {
                    &lit.plain
                })
            });
        }
        use wgpu::BindingResource::{Sampler, TextureView};
        let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(SEE_THROUGH_PASS),
            layout: &self.show.get_bind_group_layout(0),
            entries: &entries([
                TextureView(depth),
                TextureView(&to.picture),
                Sampler(&self.sampler),
                TextureView(&to.ends),
                TextureView(&to.through),
                TextureView(&to.bent),
                TextureView(&to.light),
            ]),
        });
        let targets = [target(color, None)];
        let mut pass = begin(cx, &targets, None, last);
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn entries<const N: usize>(
    resources: [wgpu::BindingResource<'_>; N],
) -> [wgpu::BindGroupEntry<'_>; N] {
    let mut binding = 0..;
    resources.map(|resource| wgpu::BindGroupEntry {
        binding: binding.next().expect("there are enough numbers"),
        resource,
    })
}

/// With a number that every pixel begins with, or what was there.
fn target(
    view: &wgpu::TextureView,
    clear: Option<f64>,
) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    let all = |v| wgpu::Color {
        r: v,
        g: v,
        b: v,
        a: v,
    };
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: clear.map_or(wgpu::LoadOp::Load, |v| wgpu::LoadOp::Clear(all(v))),
            store: wgpu::StoreOp::Store,
        },
    })
}

/// The depth of solid things is looked at and stays as it is.
fn begin<'a>(
    cx: &'a mut PassContext<'_>,
    targets: &[Option<wgpu::RenderPassColorAttachment<'_>>],
    depth: Option<&wgpu::TextureView>,
    timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'a> {
    cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(SEE_THROUGH_PASS),
        color_attachments: targets,
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: None,
            stencil_ops: None,
        }),
        timestamp_writes: timing,
        ..Default::default()
    })
}

/// How the three pipelines of a see-through kind write what they find.
pub(super) fn targets(fragment: &str) -> Vec<Option<wgpu::ColorTargetState>> {
    use wgpu::{BlendFactor, BlendOperation};
    let state = |format, src_factor, dst_factor, operation| {
        let part = wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation,
        };
        Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: part,
                alpha: part,
            }),
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    let one = BlendFactor::One;
    let add = |format| state(format, one, one, BlendOperation::Add);
    match fragment {
        "veil_ends_here" => vec![state(ENDS, one, one, BlendOperation::Max)],
        "veil_taken" => vec![
            add(SUMS),
            state(
                SUMS,
                BlendFactor::Zero,
                BlendFactor::Src,
                BlendOperation::Add,
            ),
            add(SUMS),
        ],
        _ => vec![add(COLOR_FORMAT)],
    }
}

pub(super) fn add_pass(graph: &mut RenderGraph) {
    let find = |name| graph.find(name).expect("the scene has this texture");
    let [color, depth]: [TargetId; 2] = [COLOR_TEXTURE, DEPTH_TEXTURE].map(find);
    graph.add(
        Pass::new(DECAL_PASS)
            .reads(depth)
            .writes(color)
            .after(REST_PASS)
            .before(SEE_THROUGH_PASS)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                world.resource::<Veils>().draw_decals(world, cx, &targets);
            }),
    );
    graph.add(
        Pass::new(SEE_THROUGH_PASS)
            .reads(depth)
            .writes(color)
            .after(REST_PASS)
            .before(TONE_PASS)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                world.resource::<Veils>().draw(world, cx, &targets);
            }),
    );
}

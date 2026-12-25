//! The passes that compute and show sky and haze.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use astra_engine_client::math::Mat3;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DECAL_PASS, DEPTH_TEXTURE, PassContext, SEE_THROUGH_PASS,
    SHADE_WGSL, SURROUNDINGS_WGSL, ShadeUniform, SunShade, Surroundings, View, Wgsl, wgpu, wgsl,
};
use half::f16;

/// What air does, as formulas and tables.
pub const AIR: Wgsl = wgsl!("air.wgsl");
/// What was computed for this frame.
pub const READ: Wgsl = wgsl!("read.wgsl");

use crate::air::{AGAIN_SIZE, Air, THROUGH_SIZE};
use crate::{Atmosphere, Computed, SkyImage, Skybox, SkyboxPlace};

/// As in `air.wgsl`.
const SKY_SIZE: [u32; 2] = [192, 108];
const HAZE_SIZE: [u32; 3] = [32, 32, 32];
/// The picture for reflections, and how high over the ground it is seen from, in kilometres.
const LOW_SIZE: u32 = 256;
/// The smallest version of pictures for reflections has at least this many texels along a side.
const LEAST_SIZE: u32 = 6;
const LOW: f32 = 0.001;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    air: Air,
    sun: [f32; 3],
    height: f32,
    to_sun: [f32; 3],
    near: f32,
    ground: [f32; 3],
    cover_depth: f32,
    tint: [f32; 4],
    ambient: [f32; 4],
    corner: [f32; 4],
    across: [f32; 4],
    down: [f32; 4],
    turn: [[f32; 4]; 3],
    skybox: u32,
    skybox_brightness: f32,
    overcast: f32,
    cover_height: f32,
    shade: ShadeUniform,
}

/// What this gem computes for each frame, for passes of other gems. They run after the pass
/// [`AIR_PASS`] and read it with [`AIR_WGSL`](crate::AIR_WGSL).
#[derive(Resource)]
pub struct AirOnGpu {
    /// For bind group 0 of pipelines. Fragment and compute shaders can read it.
    pub layout: wgpu::BindGroupLayout,
    /// Bind group 0.
    pub group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// For [`below`](Self::below).
    below: (wgpu::Buffer, wgpu::BindGroup),
    /// Both tables, the sky, the haze, the clear sky as seen from the ground, and what covers it.
    views: [wgpu::TextureView; 6],
    /// The picture that is on the GPU. One dark pixel if there is no skybox.
    skybox: SkyImage,
    /// The same for the pass that computes the haze.
    for_haze: (wgpu::BindGroupLayout, wgpu::BindGroup),
}

/// What hides the sky in reflections, such as clouds.
///
/// This gem does not know what it is. A gem says with [`height`](Self::height) that there is
/// something, draws it in a pass before [`AIR_PASS`] and calls [`changed`](Self::changed).
/// `sky_light_below` and the functions like it then show it in front of the clear sky.
#[derive(Resource)]
pub struct SkyCover {
    /// Light, and in alpha what gets through from the sky behind. A render target and storage
    /// texture of the format [`FORMAT`](Self::FORMAT), [`SIZE`](Self::SIZE) texels wide and
    /// high. `disc_way` in [`AIR_WGSL`](crate::AIR_WGSL) says which direction a texel shows.
    pub map: wgpu::TextureView,
    /// How high over the ground these things are, in metres. Water at other places sees them
    /// at other places of the sky. Without it nothing hides the sky.
    pub height: Option<f32>,
    has_changed: AtomicBool,
}

impl SkyCover {
    /// The format of the map.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
    /// Width and height of the map in texels.
    pub const SIZE: u32 = 384;

    /// Where the map is seen from: as far under the ground as the camera is over it. A level
    /// mirror shows the same as an eye there would see through the ground.
    #[must_use]
    pub fn eye(camera: Position) -> Position {
        let mut eye = camera;
        eye.local.y = -height_over_ground(camera) * 1000.0;
        eye
    }

    /// Says that the map has new content in this frame.
    pub fn changed(&self) {
        self.has_changed.store(true, Ordering::Relaxed);
    }
}

/// In kilometres. The lowest place that is not in the ground.
fn height_over_ground(camera: Position) -> f32 {
    (camera.local.y * 0.001).clamp(0.001, 99.0)
}

/// The name of the pass that computes the sky and the haze.
pub const AIR_PASS: &str = "air";

/// The name of the pass that draws them. What is seen through the air and is not solid, like
/// clouds, comes after it.
pub const SKY_PASS: &str = "sky";

struct Drawing {
    uniform: wgpu::Buffer,
    through: wgpu::Texture,
    again: wgpu::Texture,
    /// The haze that the tables on the GPU are for.
    haze: Mutex<Option<f32>>,
    compute_group: wgpu::BindGroup,
    /// The same for the sky as seen from the ground.
    low_uniform: wgpu::Buffer,
    low_group: wgpu::BindGroup,
    /// The values that it was computed from. It is only done again when they change.
    low: Mutex<Option<Uniform>>,
    compute_sky: wgpu::ComputePipeline,
    compute_haze: wgpu::ComputePipeline,
    compute_low_sky: wgpu::ComputePipeline,
    shrink: wgpu::ComputePipeline,
    /// For each smaller version of the clear sky, of what covers it, and of both together as
    /// surfaces mirror them, how wide it is.
    smaller: [Vec<(wgpu::BindGroup, u32)>; 3],
    compute_mirror: wgpu::ComputePipeline,
    mirror_group: wgpu::BindGroup,
    /// The values that the picture to mirror was made from.
    mirrored: Mutex<Option<Uniform>>,
    depth_layout: wgpu::BindGroupLayout,
    show_sky: wgpu::RenderPipeline,
    show_haze: wgpu::RenderPipeline,
}

impl Uniform {
    /// Air and light as they are now, for an eye that has no screen.
    fn new(world: &World, eye: Position) -> Self {
        let atmosphere = world.resource::<Atmosphere>();
        let skybox = world.get_resource::<Skybox>();
        let turn = skybox.map_or(Mat3::IDENTITY, |skybox| {
            Mat3::from_quat(skybox.rotation.normalize().inverse())
        });
        let to_sun = world.resource::<Sun>().direction.normalize_or(Vec3::Y);
        // With a low sun only the blue overhead gets brighter, or the horizon would be green.
        let low = Vec3::ONE + (Vec3::from(atmosphere.tint) - Vec3::ONE) * Vec3::new(0.1, 0.24, 0.5);
        let high = ((to_sun.y - 0.05) / 0.3).clamp(0.0, 1.0);
        let height = height_over_ground(eye);
        Self {
            air: Air::with_haze(atmosphere.haze.max(0.0)),
            sun: (Vec3::from(atmosphere.sun) * std::f32::consts::PI).to_array(),
            height,
            to_sun: to_sun.to_array(),
            near: 0.0,
            ground: atmosphere.ground,
            cover_depth: height,
            tint: low
                .lerp(atmosphere.tint.into(), high)
                .extend(0.0)
                .to_array(),
            ambient: Vec3::from(world.resource::<Sun>().ambient)
                .extend(0.0)
                .to_array(),
            corner: [0.0; 4],
            across: [0.0; 4],
            down: [0.0; 4],
            turn: turn.to_cols_array_2d().map(|[x, y, z]| [x, y, z, 0.0]),
            skybox: skybox.map_or(0, |skybox| match skybox.place {
                SkyboxPlace::Behind => 1,
                SkyboxPlace::Instead => 2,
            }),
            skybox_brightness: skybox.map_or(0.0, |skybox| skybox.brightness),
            overcast: atmosphere.overcast.clamp(0.0, 1.0),
            cover_height: 0.0,
            shade: ShadeUniform::default(),
        }
    }
}

impl AirOnGpu {
    fn bind(&mut self, gpu: &Gpu, image: SkyImage) {
        let what = ([&self.uniform, &self.below.0], &self.sampler, &self.views);
        let skybox = image.upload(gpu);
        [self.group, self.below.1] = air_groups(gpu, &self.layout, what, &skybox);
        self.for_haze.1 = haze_group(gpu, &self.for_haze.0, &skybox);
        self.skybox = image;
    }

    /// The same as [`group`](Self::group) for another eye, which may be under the ground, and
    /// with this much of the sky hidden. What is made for the camera, such as the haze, is not
    /// for that eye, but all formulas are. Only this group can be bound while
    /// [`SkyCover::map`] is written. There is one such eye in each frame.
    pub fn below(
        &self,
        world: &World,
        gpu: &Gpu,
        eye: Position,
        overcast: f32,
    ) -> &wgpu::BindGroup {
        let values = Uniform {
            height: eye.local.y * 0.001,
            overcast,
            shade: world.resource::<SunShade>().uniform(eye),
            ..Uniform::new(world, eye)
        };
        let bytes = bytemuck::bytes_of(&values);
        gpu.queue.write_buffer(&self.below.0, 0, bytes);
        &self.below.1
    }
}

/// The group with the skybox, whose colours the haze takes.
fn haze_group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    skybox: &wgpu::TextureView,
) -> wgpu::BindGroup {
    group(gpu, layout, [wgpu::BindingResource::TextureView(skybox)])
}

/// The groups for the camera and for the eye of [`AirOnGpu::below`].
fn air_groups(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    (uniforms, sampler, views): ([&wgpu::Buffer; 2], &wgpu::Sampler, &[wgpu::TextureView; 6]),
    skybox: &wgpu::TextureView,
) -> [wgpu::BindGroup; 2] {
    let [through, again, sky, haze, low_sky, cover] =
        views.each_ref().map(wgpu::BindingResource::TextureView);
    // Who uses the second one is drawing the cover, and nobody can read it at the same time.
    let covers = [cover, low_sky.clone()];
    let [mine, below] = [0, 1].map(|i| {
        group(
            gpu,
            layout,
            [
                uniforms[i].as_entire_binding(),
                wgpu::BindingResource::Sampler(sampler),
                through.clone(),
                again.clone(),
                sky.clone(),
                haze.clone(),
                wgpu::BindingResource::TextureView(skybox),
                low_sky.clone(),
                covers[i].clone(),
            ],
        )
    });
    [mine, below]
}

/// Sends another picture to the GPU.
pub fn bring_skybox(gpu: Res<Gpu>, skybox: Option<Res<Skybox>>, mut air: ResMut<AirOnGpu>) {
    if let Some(skybox) = skybox
        && !air.skybox.is(&skybox.image)
    {
        air.bind(&gpu, skybox.image.clone());
    }
}

pub fn start(
    mut commands: Commands,
    gpu: Res<Gpu>,
    shade: Res<SunShade>,
    around: Res<Surroundings>,
    mut graph: ResMut<RenderGraph>,
) {
    let [color, depth] = [COLOR_TEXTURE, DEPTH_TEXTURE]
        .map(|name| graph.find(name).expect("the scene has this texture"));
    let (drawing, air, cover) = Drawing::new(&gpu, &shade, &around);
    commands.insert_resource(air);
    commands.insert_resource(cover);
    let drawing = Arc::new(drawing);
    let computing = drawing.clone();
    graph.add(
        Pass::new(AIR_PASS)
            .before(SKY_PASS)
            .always()
            .run(move |world, cx| computing.compute(world, cx)),
    );
    graph.add(
        Pass::new(SKY_PASS)
            .reads(depth)
            .writes(color)
            .after(DECAL_PASS)
            .before(SEE_THROUGH_PASS)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                drawing.show(world, cx, &targets);
            }),
    );
}

impl Drawing {
    fn new(gpu: &Gpu, shade: &SunShade, around: &Surroundings) -> (Self, AirOnGpu, SkyCover) {
        let device = &gpu.device;
        let texture_with = |label, [width, height, depth]: [u32; 3], usage, mip_level_count| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: depth,
                },
                mip_level_count,
                sample_count: 1,
                dimension: match depth {
                    1 => wgpu::TextureDimension::D2,
                    _ => wgpu::TextureDimension::D3,
                },
                format: wgpu::TextureFormat::Rgba16Float,
                usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let texture = |label, size, usage| texture_with(label, size, usage, 1);
        let table = |label, [width, height]: [usize; 2]| {
            let size = [width as u32, height as u32, 1];
            texture(label, size, wgpu::TextureUsages::COPY_DST)
        };
        let through = table("light through air", THROUGH_SIZE);
        let again = table("light turned aside again", AGAIN_SIZE);
        let [width, height] = SKY_SIZE;
        let stored = wgpu::TextureUsages::STORAGE_BINDING;
        let sky = texture("sky", [width, height, 1], stored);
        // With smaller versions of themselves, for rough water.
        let disc = |label, size: u32, usage| {
            let levels = (size / LEAST_SIZE).ilog2() + 1;
            texture_with(label, [size, size, 1], usage, levels)
        };
        let low_sky = disc("sky from the ground", LOW_SIZE, stored);
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let cover = disc("what covers the sky", SkyCover::SIZE, stored | target);
        let mirror = disc("mirrored sky", SkyCover::SIZE, stored);
        around.show_sky(Some(&mirror.create_view(&Default::default())));
        let levels = |texture: &wgpu::Texture| -> Vec<_> {
            (0..texture.mip_level_count())
                .map(|level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect()
        };
        let [low_levels, cover_levels, mirror_levels] = [&low_sky, &cover, &mirror].map(levels);
        let haze_volume = texture("haze", HAZE_SIZE, stored);
        // A binding of its own, because a texture cannot be written at two places at once.
        let unused = texture("unused haze", [1, 1, 2], stored);
        let [sky, low_sky, cover, haze_volume, unused] =
            [sky, low_sky, cover, haze_volume, unused].map(|t| t.create_view(&Default::default()));
        around.show_haze(Some(&haze_volume));
        let [uniform, low_uniform, below_uniform] = [(); 3].map(|()| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("air"),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let layout = |label, stages, last: &[wgpu::BindingType], more: &[_]| {
            let picture = |view_dimension| texture_binding(view_dimension, true);
            let first = [
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                picture(wgpu::TextureViewDimension::D2),
                picture(wgpu::TextureViewDimension::D2),
            ];
            let entries: Vec<_> = (0..)
                .zip(first.iter().chain(last))
                .map(|(binding, &ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: stages,
                    ty,
                    count: None,
                })
                .chain(more.iter().copied())
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let storage = |view_dimension| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension,
        };
        let compute_layout = layout(
            "air",
            wgpu::ShaderStages::COMPUTE,
            &[
                storage(wgpu::TextureViewDimension::D2),
                storage(wgpu::TextureViewDimension::D3),
            ],
            &SunShade::layout(6, wgpu::ShaderStages::COMPUTE),
        );
        let air_layout = layout(
            "sky",
            wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
            &[
                texture_binding(wgpu::TextureViewDimension::D2, true),
                texture_binding(wgpu::TextureViewDimension::D3, true),
                texture_binding(wgpu::TextureViewDimension::Cube, true),
                texture_binding(wgpu::TextureViewDimension::D2, true),
                texture_binding(wgpu::TextureViewDimension::D2, true),
            ],
            &[],
        );
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("depth"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("air"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };

        // A single thing in a group of its own, for compute shaders.
        let single = |label, ty| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty,
                    count: None,
                }],
            })
        };
        let haze_layout = single(
            "colours of haze",
            texture_binding(wgpu::TextureViewDimension::Cube, true),
        );
        let mirror_layout = single("mirrored sky", storage(wgpu::TextureViewDimension::D2));
        let compute = |module: &wgpu::ShaderModule, entry, groups: &[Option<&_>]| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout(groups)),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let module = gpu.shader("air", &[SHADE_WGSL, AIR, wgsl!("prepare.wgsl")]);
        let [compute_sky, compute_low_sky] =
            ["sky", "low_sky"].map(|entry| compute(&module, entry, &[Some(&compute_layout)]));
        let groups = [Some(&compute_layout), Some(&haze_layout)];
        let compute_haze = compute(&module, "haze", &groups);
        let module = gpu.shader(
            "mirrored sky",
            &[
                SHADE_WGSL,
                AIR,
                READ,
                SURROUNDINGS_WGSL,
                wgsl!("mirror.wgsl"),
            ],
        );
        let groups = [Some(&air_layout), Some(&mirror_layout)];
        let compute_mirror = compute(&module, "mirror", &groups);
        let mirror_group = group(
            gpu,
            &mirror_layout,
            [wgpu::BindingResource::TextureView(&mirror_levels[0])],
        );

        let shrink_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shrink"),
            entries: &[
                texture_binding(wgpu::TextureViewDimension::D2, true),
                storage(wgpu::TextureViewDimension::D2),
            ]
            .map(|ty| wgpu::BindGroupLayoutEntry {
                binding: u32::from(matches!(ty, wgpu::BindingType::StorageTexture { .. })),
                visibility: wgpu::ShaderStages::COMPUTE,
                ty,
                count: None,
            }),
        });
        let module = gpu.shader("shrink", &[SHADE_WGSL, AIR, wgsl!("shrink.wgsl")]);
        let shrink = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("shrink"),
            layout: Some(&pipeline_layout(&[
                Some(&compute_layout),
                Some(&shrink_layout),
            ])),
            module: &module,
            entry_point: Some("shrink"),
            compilation_options: Default::default(),
            cache: None,
        });
        let smaller = [&low_levels, &cover_levels, &mirror_levels].map(|levels| {
            levels
                .windows(2)
                .zip(1..)
                .map(|(pair, level)| {
                    let views = [&pair[0], &pair[1]].map(wgpu::BindingResource::TextureView);
                    let size = pair[1].texture().width() >> level;
                    (group(gpu, &shrink_layout, views), size)
                })
                .collect()
        });

        let module = gpu.shader("sky", &[SHADE_WGSL, AIR, READ, wgsl!("show.wgsl")]);
        let layout = pipeline_layout(&[Some(&air_layout), Some(&depth_layout)]);
        let show = |entry, depth_compare, target| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(depth_compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Where the depth is 0 there is nothing.
        let show_sky = show("sky", wgpu::CompareFunction::Equal, COLOR_FORMAT.into());
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let target = wgpu::ColorTargetState {
            format: COLOR_FORMAT,
            blend: Some(wgpu::BlendState {
                color: over,
                alpha: over,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        };
        let show_haze = show("haze", wgpu::CompareFunction::Less, target);

        let dark = SkyImage::dark();
        let dark_view = dark.upload(gpu);
        let views = [through.clone(), again.clone()].map(|t| t.create_view(&Default::default()));
        let [through_view, again_view] = views;
        let views = [through_view, again_view, sky, haze_volume, low_sky, cover];
        let [through_view, again_view, sky, haze_volume, ..] =
            views.each_ref().map(wgpu::BindingResource::TextureView);
        let [shade_map, shade_sampler] = shade.entries(6).map(|entry| entry.resource);
        let compute_group = |uniform: &wgpu::Buffer, sky, haze| {
            group(
                gpu,
                &compute_layout,
                [
                    uniform.as_entire_binding(),
                    wgpu::BindingResource::Sampler(&sampler),
                    through_view.clone(),
                    again_view.clone(),
                    sky,
                    haze,
                    shade_map.clone(),
                    shade_sampler.clone(),
                ],
            )
        };
        let low_group = compute_group(
            &low_uniform,
            wgpu::BindingResource::TextureView(&low_levels[0]),
            wgpu::BindingResource::TextureView(&unused),
        );
        let compute_group = compute_group(&uniform, sky, haze_volume);
        let what = ([&uniform, &below_uniform], &sampler, &views);
        let [air_group, below_group] = air_groups(gpu, &air_layout, what, &dark_view);
        let haze_group = haze_group(gpu, &haze_layout, &dark_view);
        let cover = SkyCover {
            map: cover_levels[0].clone(),
            height: None,
            has_changed: AtomicBool::new(false),
        };
        let air = AirOnGpu {
            group: air_group,
            below: (below_uniform, below_group),
            layout: air_layout,
            uniform: uniform.clone(),
            sampler,
            views,
            skybox: dark,
            for_haze: (haze_layout, haze_group),
        };
        let drawing = Self {
            uniform,
            through,
            again,
            haze: Mutex::new(None),
            compute_group,
            low_uniform,
            low_group,
            low: Mutex::new(None),
            compute_sky,
            compute_haze,
            compute_low_sky,
            shrink,
            smaller,
            compute_mirror,
            mirror_group,
            mirrored: Mutex::new(None),
            depth_layout,
            show_sky,
            show_haze,
        };
        (drawing, air, cover)
    }

    fn compute(&self, world: &World, cx: &mut PassContext<'_>) {
        let Some(view) = View::of_frame(world, cx.size) else {
            return;
        };
        let atmosphere = world.resource::<Atmosphere>();
        let mut haze = self.haze.lock().expect("no panic while held");
        if *haze != Some(atmosphere.haze) {
            let tables = &world.resource::<Computed>().0;
            fill(cx.gpu, &self.through, &tables.through);
            fill(cx.gpu, &self.again, &tables.again);
            *haze = Some(atmosphere.haze);
        }
        let rays = view.rays();
        let wide = |v: Vec3| v.extend(0.0).to_array();
        let cover = world.resource::<SkyCover>();
        let values = Uniform {
            near: rays.near,
            corner: wide(rays.corner),
            across: wide(rays.across),
            down: wide(rays.down),
            cover_height: cover.height.map_or(0.0, |height| height.max(1.0) * 0.001),
            shade: world.resource::<SunShade>().uniform(view.position()),
            ..Uniform::new(world, view.position())
        };
        let bytes = bytemuck::bytes_of(&values);
        cx.gpu.queue.write_buffer(&self.uniform, 0, bytes);
        // Nothing in here changes with the camera.
        let low = Uniform {
            height: LOW,
            near: 0.0,
            corner: [0.0; 4],
            across: [0.0; 4],
            down: [0.0; 4],
            overcast: 0.0,
            cover_depth: 0.0,
            cover_height: 0.0,
            ambient: [0.0; 4],
            shade: ShadeUniform::default(),
            ..values
        };
        let mut last = self.low.lock().expect("no panic while held");
        let is_new = *last != Some(low);
        if is_new {
            let bytes = bytemuck::bytes_of(&low);
            cx.gpu.queue.write_buffer(&self.low_uniform, 0, bytes);
            *last = Some(low);
        }
        let seen = Uniform {
            overcast: values.overcast,
            cover_height: values.cover_height,
            ambient: values.ambient,
            ..low
        };
        let is_covered = cover.has_changed.swap(false, Ordering::Relaxed);
        let mut last = self.mirrored.lock().expect("no panic while held");
        let is_mirrored = is_covered || *last != Some(seen);
        *last = Some(seen);
        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("air"),
            timestamp_writes: timing,
        });
        pass.set_bind_group(0, &self.compute_group, &[]);
        pass.set_pipeline(&self.compute_sky);
        let [width, height] = SKY_SIZE.map(|side| side.div_ceil(8));
        pass.dispatch_workgroups(width, height, 1);
        if is_new {
            pass.set_pipeline(&self.compute_low_sky);
            pass.set_bind_group(0, &self.low_group, &[]);
            pass.dispatch_workgroups(LOW_SIZE / 8, LOW_SIZE / 8, 1);
            pass.set_bind_group(0, &self.compute_group, &[]);
        }
        let air = world.resource::<AirOnGpu>();
        for (i, is_new) in [is_new, is_covered, is_mirrored].into_iter().enumerate() {
            if !is_new {
                continue;
            }
            if i == 2 {
                // Made from the other two.
                pass.set_pipeline(&self.compute_mirror);
                pass.set_bind_group(0, &air.group, &[]);
                pass.set_bind_group(1, &self.mirror_group, &[]);
                let count = SkyCover::SIZE.div_ceil(8);
                pass.dispatch_workgroups(count, count, 1);
                pass.set_bind_group(0, &self.compute_group, &[]);
            }
            pass.set_pipeline(&self.shrink);
            for (group, size) in &self.smaller[i] {
                pass.set_bind_group(1, group, &[]);
                pass.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), 1);
            }
        }
        pass.set_pipeline(&self.compute_haze);
        pass.set_bind_group(1, &air.for_haze.1, &[]);
        pass.dispatch_workgroups(HAZE_SIZE[0] / 8, HAZE_SIZE[1] / 8, 1);
    }

    fn show(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        if View::of_frame(world, cx.size).is_none() {
            return;
        }
        // The depth is another texture after the window has changed its size.
        let group = group(
            cx.gpu,
            &self.depth_layout,
            [wgpu::BindingResource::TextureView(depth)],
        );
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            // Without operations it is only read, so the shader may read it too.
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: timing,
            ..Default::default()
        });
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, &group, &[]);
        for pipeline in [&self.show_haze, &self.show_sky] {
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

fn texture_binding(
    view_dimension: wgpu::TextureViewDimension,
    filterable: bool,
) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension,
        multisampled: false,
    }
}

fn group<const N: usize>(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    resources: [wgpu::BindingResource<'_>; N],
) -> wgpu::BindGroup {
    let mut binding = 0;
    let entries = resources.map(|resource| {
        binding += 1;
        wgpu::BindGroupEntry {
            binding: binding - 1,
            resource,
        }
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("air"),
        layout,
        entries: &entries,
    })
}

fn fill(gpu: &Gpu, texture: &wgpu::Texture, values: &[Vec3]) {
    let texels: Vec<[u16; 4]> = values
        .iter()
        .map(|v| [v.x, v.y, v.z, 1.0].map(|c| f16::from_f32(c).to_bits()))
        .collect();
    gpu.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 8),
            rows_per_image: None,
        },
        texture.size(),
    );
}

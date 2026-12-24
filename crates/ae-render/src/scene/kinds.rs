//! Kinds of materials: each has a shader of its own, and is drawn on its own.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use ae_ecs::prelude::*;

use super::draw::{COLOR_FORMAT, OPAQUE_PASS};
use super::regolith::Regolith;
use super::{LIGHT_WGSL, SCENE_WGSL, Scene, SceneBuffers};
use crate::{Gpu, LIGHTS_WGSL, LocalLights, NO_LIGHTS_WGSL, SHADE_WGSL, Wgsl, wgsl};

/// What a [`Kind`] gets for each pixel, and what it gives: the structs `Pixel` and `Surface`.
/// `surface_library.wgsl` has the functions that it can call.
pub const SURFACE_WGSL: Wgsl = wgsl!("surface.wgsl");

/// How many kinds a scene can have, with the plain one.
pub const MAX_KINDS: usize = 256;

/// A kind of material of a [`Scene`]. The default one is the plain one, which has no shader of
/// its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct KindId(pub(super) u32);

impl KindId {
    /// The kind of a [`Material`](super::Material) that has only a colour and textures.
    pub const PLAIN: Self = Self(0);
}

/// How everything of one kind of material gets its look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    /// What messages call it.
    pub name: String,
    /// WGSL with a function `surface(at: Pixel) -> Surface`, see [`SURFACE_WGSL`]. It can call
    ///
    /// - `own_number(at.material, word) -> f32`, `own_color(at.material, word) -> vec3f` and
    ///   `own_texture(at.material, word) -> u32` for the words of
    ///   [`Scene::set_words`];
    /// - `look_up(texture, uv) -> vec4f` for a texture.
    pub wgsl: Arc<str>,
}

/// For meshes, and for Regolith ones.
type Pair = [wgpu::RenderPipeline; 2];

/// The pipelines of one kind.
#[derive(Clone)]
pub(super) struct Lit {
    pub plain: Pair,
    pub with_lamps: Pair,
}

#[derive(Default)]
struct Slot {
    /// The last one that worked.
    lit: Option<Lit>,
    /// The change of the kind that was asked for last, and the last that came back.
    asked: u32,
    came: u32,
    mistake: Option<String>,
}

struct Job {
    kind: usize,
    version: u32,
    wgsl: Arc<str>,
    name: String,
}

struct Done {
    kind: usize,
    version: u32,
    result: Result<Lit, String>,
}

/// The pipelines of all kinds. New ones are made beside the game, and until they are ready the
/// last one that worked is drawn, or the plain one.
#[derive(Resource)]
pub struct Kinds {
    slots: Vec<Slot>,
    maker: Maker,
    /// The way to the thread that makes pipelines, which is there once something was asked for.
    jobs: Option<Sender<Job>>,
    done: Option<Mutex<Receiver<Done>>>,
}

/// What pipelines are made of besides the kind.
#[derive(Clone)]
struct Maker {
    gpu: Gpu,
    scene: [wgpu::BindGroupLayout; 2],
    lights: wgpu::BindGroupLayout,
}

impl Kinds {
    pub(super) fn new(gpu: &Gpu, buffers: &SceneBuffers, lights: &LocalLights) -> Self {
        let maker = Maker {
            gpu: gpu.clone(),
            scene: buffers.draw_layouts().map(Clone::clone),
            lights: lights.layout().clone(),
        };
        let lit = maker.lit(wgsl!("plain.wgsl").source);
        let plain = Slot {
            lit: Some(lit.unwrap_or_else(|error| panic!("{error}"))),
            ..Slot::default()
        };
        Self {
            slots: vec![plain],
            maker,
            jobs: None,
            done: None,
        }
    }

    /// For everything, whatever its kind, where the picture tells how something is drawn.
    pub(super) fn shown(&self) -> Pair {
        let maker = &self.maker;
        let module = maker.module(wgsl!("plain.wgsl").source, false);
        let module = module.unwrap_or_else(|error| panic!("{error}"));
        maker.pipelines(&module, false, "shown")
    }

    pub(super) fn lit(&self, kind: usize) -> &Lit {
        let own = self.slots.get(kind).and_then(|slot| slot.lit.as_ref());
        let plain = &self.slots[0].lit;
        own.or(plain.as_ref())
            .expect("the plain one is always there")
    }

    /// What is wrong with the newest shader of a kind, if it did not work.
    pub fn mistake(&self, kind: KindId) -> Option<&str> {
        self.slots.get(kind.0 as usize)?.mistake.as_deref()
    }

    /// Whether the newest shaders of all kinds are drawn, or have a mistake.
    pub fn is_ready(&self, scene: &Scene) -> bool {
        let all = scene.kinds.iter().enumerate().skip(1);
        let mut waits = all.filter(|(i, kind)| {
            let slot = self.slots.get(*i);
            slot.is_none_or(|slot| slot.came != kind.version)
        });
        waits.next().is_none()
    }

    /// Asks for what is new in the scene, and takes what is ready. With `waits`, all of it is
    /// ready afterwards.
    pub(super) fn update(&mut self, scene: &Scene, waits: bool) {
        self.slots.resize_with(scene.kinds.len(), Slot::default);
        for (i, kind) in scene.kinds.iter().enumerate().skip(1) {
            if self.slots[i].asked != kind.version {
                self.slots[i].asked = kind.version;
                let job = Job {
                    kind: i,
                    version: kind.version,
                    wgsl: Arc::clone(&kind.kind.wgsl),
                    name: kind.kind.name.clone(),
                };
                self.ask(job);
            }
        }
        while !self.is_ready(scene) {
            let Some(done) = &self.done else { return };
            let done = done.lock().unwrap_or_else(PoisonError::into_inner);
            let next = if waits {
                done.recv().ok()
            } else {
                done.try_recv().ok()
            };
            drop(done);
            let Some(done) = next else { return };
            let slot = &mut self.slots[done.kind];
            slot.came = done.version;
            match done.result {
                Ok(lit) => (slot.lit, slot.mistake) = (Some(lit), None),
                Err(mistake) => slot.mistake = Some(mistake),
            }
        }
    }

    fn ask(&mut self, job: Job) {
        if self.jobs.is_none() {
            let (jobs, work) = channel::<Job>();
            let (ready, done) = channel();
            let maker = self.maker.clone();
            let run = move || {
                // Ends when the application does.
                while let Ok(job) = work.recv() {
                    let result = maker.lit(&job.wgsl);
                    let result = result.map_err(|error| format!("{}: {error}", job.name));
                    let done = Done {
                        kind: job.kind,
                        version: job.version,
                        result,
                    };
                    if ready.send(done).is_err() {
                        return;
                    }
                }
            };
            let thread = std::thread::Builder::new().name("materials".into());
            // Without a thread, everything stays plain.
            if thread.spawn(run).is_err() {
                return;
            }
            self.jobs = Some(jobs);
            self.done = Some(Mutex::new(done));
        }
        if let Some(jobs) = &self.jobs {
            _ = jobs.send(job);
        }
    }
}

impl Maker {
    fn lit(&self, surface: &str) -> Result<Lit, String> {
        let make = |has_lamps| {
            let module = self.module(surface, has_lamps)?;
            let device = &self.gpu.device;
            let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let pair = self.pipelines(&module, has_lamps, "fragment");
            match pollster::block_on(errors.pop()) {
                None => Ok(pair),
                Some(error) => Err(error.to_string()),
            }
        };
        Ok(Lit {
            plain: make(false)?,
            with_lamps: make(true)?,
        })
    }

    fn module(&self, surface: &str, has_lamps: bool) -> Result<wgpu::ShaderModule, String> {
        let lamps = if has_lamps {
            LIGHTS_WGSL
        } else {
            NO_LIGHTS_WGSL
        };
        let parts = [
            SCENE_WGSL,
            SHADE_WGSL,
            LIGHT_WGSL,
            lamps,
            SURFACE_WGSL,
            wgsl!("opaque.wgsl"),
        ];
        self.gpu.try_shader(OPAQUE_PASS, &parts, surface)
    }

    fn pipelines(&self, module: &wgpu::ShaderModule, has_lamps: bool, fragment: &str) -> Pair {
        let device = &self.gpu.device;
        let [scene, textures] = &self.scene;
        let groups = [Some(scene), Some(textures), None, Some(&self.lights)];
        let used = if has_lamps { 4 } else { 2 };
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(OPAQUE_PASS),
            bind_group_layouts: &groups[..used],
            immediate_size: 0,
        });
        let meshes = SceneBuffers::VERTEX_BUFFERS.map(Some);
        let regolith = [Some(Regolith::VERTEX_BUFFER)];
        let kinds: [(_, &[_]); 2] = [("vertex", &meshes), ("placed_vertex", &regolith)];
        kinds.map(|(vertex, vertex_buffers)| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(OPAQUE_PASS),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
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
                    module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }
}

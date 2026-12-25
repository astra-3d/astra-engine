//! Kinds of materials: each has a shader of its own, and is drawn on its own.

use std::panic::resume_unwind;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use ae_ecs::prelude::*;

use super::draw::{COLOR_FORMAT, OPAQUE_PASS};
use super::loose::Loose;
use super::regolith::Regolith;
use super::veil::{self, VEIL_WGSL, Veils};
use super::{LIGHT_WGSL, SCENE_WGSL, Scene, SceneBuffers};
use crate::{Gpu, LIGHTS_WGSL, LocalLights, NO_LIGHTS_WGSL, SHADE_WGSL, SHADOW_WGSL, Wgsl, wgsl};

/// What a [`Kind`] gets for each pixel, and what it gives: the structs `Pixel` and `Surface`.
pub const SURFACE_WGSL: Wgsl = wgsl!("surface.wgsl");

/// The functions that the WGSL of a [`Kind`] can call for its words and textures, for passes that
/// draw such a kind themselves. Those have to name what
/// [`SceneBuffers::material_layout`] and [`SceneBuffers::draw_layouts`] bind as this expects it.
pub const KIND_WGSL: Wgsl = wgsl!("calls.wgsl");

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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    /// What messages call it.
    pub name: String,
    /// WGSL with a function `surface(at: Pixel) -> Surface`, see [`SURFACE_WGSL`]. It can call
    ///
    /// - `own_number(at.material, word) -> f32`, `own_color(at.material, word) -> vec3f` and
    ///   `own_texture(at.material, word) -> u32` for the words of
    ///   [`Scene::set_words`];
    /// - `look_up(texture, uv) -> vec4f` for a texture, `look_up_at(texture, uv, across, down)`
    ///   with how the coordinates change from pixel to pixel, and `look_up_still(texture, uv)` for
    ///   its finest version;
    /// - `to_own(at.thing, way) -> vec3f` for a direction in the world as one on the thing, and
    ///   `from_own` for the inverse;
    /// - `gap(at) -> f32` for the metres to the next solid thing behind it, and
    ///   `picture_behind(at, way, blur) -> vec3f` for how the solid things there look, moved by a
    ///   part of the picture. Both only work for a [`see_through`](Self::see_through) kind.
    pub wgsl: Arc<str>,
    /// Nothing is drawn where its opacity is below 0.5.
    pub holes: bool,
    /// It is seen from behind as well.
    pub both_sides: bool,
    /// Things behind it are seen, as the last fields of `Surface` say. Such things need no order.
    pub see_through: bool,
    /// How far it moves corners at most, in metres. If it is more than 0, the WGSL has another
    /// function `moved(at: Pixel) -> vec3f`, which gives the way in the world. It cannot call
    /// `look_up`. Everything in the scene is drawn from so much further away, so it should not be
    /// more than needed.
    pub reach: f32,
}

impl Kind {
    /// Its WGSL for a pass of its own, with the constants that go before it. Nothing is seen
    /// through it there.
    pub fn solid_wgsl(&self) -> String {
        let solid = Self {
            see_through: false,
            ..self.clone()
        };
        solid.flags() + &solid.wgsl
    }

    /// What comes before its own WGSL and tells the rest of the shader what it is.
    fn flags(&self) -> String {
        let moves = self.reach > 0.0;
        let mut flags = format!(
            "const HOLES: bool = {};\nconst BOTH_SIDES: bool = {};\nconst MOVES: bool = {moves};\n\
             const REACH: f32 = {:?}f;\nconst WANTS_OWN: bool = {};\n",
            self.holes,
            self.both_sides,
            self.reach.clamp(0.0, 1e6),
            self.wgsl.contains(".own"),
        );
        if !self.see_through {
            flags += "fn gap(at: Pixel) -> f32 { return 1e6; }\nfn picture_behind(at: Pixel, way: vec2f, blur: f32) -> vec3f { return vec3f(); }\n";
        }
        if !moves {
            flags += "fn moved(at: Pixel) -> vec3f { return vec3f(); }\n";
        }
        flags
    }

    /// The plain one with holes where the opacity is less than `cut`, seen from both sides.
    pub(super) fn with_holes(cut: f32) -> Self {
        // Few different ones, as each has a shader.
        let cut = (cut.clamp(0.05, 1.0) * 20.0).round() / 20.0;
        let source = wgsl!("plain.wgsl").source;
        let own = "out.opacity = material.base_color.a * texel.a";
        let wgsl = source.replace(own, &format!("{own} * {:?}", 0.5 / cut));
        Self {
            name: format!("plain with holes below {cut}"),
            wgsl: wgsl.into(),
            holes: true,
            both_sides: true,
            ..Self::default()
        }
    }

    /// The plain one, seen from both sides.
    pub(super) fn thin() -> Self {
        Self {
            name: "plain, from both sides".into(),
            both_sides: true,
            ..Self::plain()
        }
    }

    /// The plain one, as see-through as its opacity says.
    pub(super) fn clear(both_sides: bool) -> Self {
        Self {
            name: "plain, see-through".into(),
            both_sides,
            see_through: true,
            ..Self::plain()
        }
    }

    pub(super) fn plain() -> Self {
        Self {
            name: "plain".into(),
            wgsl: wgsl!("plain.wgsl").source.into(),
            ..Self::default()
        }
    }
}

/// For meshes, for Regolith ones, and for what is loose of these.
type Ways = [wgpu::RenderPipeline; 3];
/// The entry points for them.
const VERTICES: [&str; 3] = ["vertex", "placed_vertex", "grain_vertex"];
/// For pictures that tell how something is drawn.
const SHOWS_HOW: &[(&str, f64)] = &[("SHOWS_HOW", 1.0)];

/// The pipelines of one kind.
#[derive(Clone)]
pub(super) struct Lit {
    pub plain: Ways,
    pub with_lamps: Ways,
    /// What a see-through kind has besides: its ends, and what light it takes away.
    pub veil: Option<[Ways; 2]>,
    /// For the map of the shadows, if those of the plain kind are not right for it.
    casts: Option<Ways>,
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
    of: Kind,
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
    veil: wgpu::BindGroupLayout,
}

impl Kinds {
    pub(super) fn new(
        gpu: &Gpu,
        buffers: &SceneBuffers,
        lights: &LocalLights,
        veils: &Veils,
    ) -> Self {
        let maker = Maker {
            gpu: gpu.clone(),
            scene: buffers.draw_layouts().map(Clone::clone),
            lights: lights.layout().clone(),
            veil: veils.own_layout().clone(),
        };
        let lit = maker.lit(&Kind::plain());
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
    pub(super) fn shown(&self) -> Ways {
        let maker = &self.maker;
        let module = maker.module(&Kind::plain(), false);
        let module = module.unwrap_or_else(|error| panic!("{error}"));
        VERTICES.map(|vertex| maker.pipeline(&module, &Kind::plain(), false, (vertex, "shown")))
    }

    pub(super) fn lit(&self, kind: usize) -> &Lit {
        let own = self.slots.get(kind).and_then(|slot| slot.lit.as_ref());
        let plain = &self.slots[0].lit;
        own.or(plain.as_ref())
            .expect("the plain one is always there")
    }

    /// How a kind casts shadows. One that is see-through does not.
    pub(super) fn casts(&self, kind: usize) -> Option<&Ways> {
        let lit = self.lit(kind);
        let plain = || self.slots[0].lit.as_ref()?.casts.as_ref();
        if lit.veil.is_some() {
            return None;
        }
        lit.casts.as_ref().or_else(plain)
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
                    of: kind.kind.clone(),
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
                let mut waiting: Vec<Job> = Vec::new();
                loop {
                    if waiting.is_empty() {
                        match work.recv() {
                            Ok(job) => waiting.push(job),
                            Err(_) => return,
                        }
                    }
                    // Only the newest of each kind, as somebody may be pulling at a value.
                    for job in work.try_iter() {
                        match waiting.iter_mut().find(|old| old.kind == job.kind) {
                            Some(old) => *old = job,
                            None => waiting.push(job),
                        }
                    }
                    let job = waiting.remove(0);
                    let result = maker.lit(&job.of);
                    let result = result.map_err(|error| format!("{}: {error}", job.of.name));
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
    fn lit(&self, kind: &Kind) -> Result<Lit, String> {
        // Somebody may be waiting for it, so all are made at the same time.
        std::thread::scope(|threads| {
            let make = |has_lamps, vertex, fragment| {
                threads.spawn(move || {
                    let module = self.module(kind, has_lamps)?;
                    // It hears only what this thread does.
                    let errors = self
                        .gpu
                        .device
                        .push_error_scope(wgpu::ErrorFilter::Validation);
                    let made = self.pipeline(&module, kind, has_lamps, (vertex, fragment));
                    match pollster::block_on(errors.pop()) {
                        None => Ok(made),
                        Some(error) => Err(error.to_string()),
                    }
                })
            };
            let look = if kind.see_through {
                "veil_light"
            } else {
                "fragment"
            };
            let all = [false, true].map(|has_lamps| VERTICES.map(|v| make(has_lamps, v, look)));
            let more = kind.see_through.then(|| {
                ["veil_ends_here", "veil_taken"].map(|f| VERTICES.map(|v| make(false, v, f)))
            });
            let is_special = kind.holes || kind.both_sides || kind.reach > 0.0;
            let is_plain = *kind == Kind::plain();
            let casts = (is_plain || is_special && !kind.see_through)
                .then(|| VERTICES.map(|v| make(false, v, "casts")));
            let join = |ways: [std::thread::ScopedJoinHandle<'_, _>; 3]| {
                let [a, b, c] = ways.map(|made| made.join().unwrap_or_else(|p| resume_unwind(p)));
                Ok::<Ways, String>([a?, b?, c?])
            };
            let [plain, with_lamps] = all.map(join);
            let veil = match more.map(|more| more.map(join)) {
                Some([ends, taken]) => Some([ends?, taken?]),
                None => None,
            };
            let casts = casts.map(join).transpose()?;
            Ok(Lit {
                casts,
                plain: plain?,
                with_lamps: with_lamps?,
                veil,
            })
        })
    }

    fn module(&self, kind: &Kind, has_lamps: bool) -> Result<wgpu::ShaderModule, String> {
        let lamps = if has_lamps {
            LIGHTS_WGSL
        } else {
            NO_LIGHTS_WGSL
        };
        let mut parts = vec![
            SCENE_WGSL,
            SHADE_WGSL,
            SHADOW_WGSL,
            LIGHT_WGSL,
            lamps,
            SURFACE_WGSL,
            KIND_WGSL,
            wgsl!("colors.wgsl"),
            wgsl!("opaque.wgsl"),
        ];
        if kind.see_through {
            parts.extend([VEIL_WGSL, wgsl!("blur.wgsl"), wgsl!("through.wgsl")]);
        }
        let own = kind.flags() + &kind.wgsl;
        self.gpu.try_shader(OPAQUE_PASS, &parts, &own)
    }

    fn pipeline(
        &self,
        module: &wgpu::ShaderModule,
        kind: &Kind,
        has_lamps: bool,
        (vertex, fragment): (&str, &str),
    ) -> wgpu::RenderPipeline {
        let device = &self.gpu.device;
        let [scene, textures] = &self.scene;
        // What a shader does not use does not have to be bound either.
        let veil = kind.see_through.then_some(&self.veil);
        let groups = [Some(scene), Some(textures), veil, Some(&self.lights)];
        let used = match (has_lamps, kind.see_through) {
            (true, _) => 4,
            (_, true) => 3,
            _ => 2,
        };
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(OPAQUE_PASS),
            bind_group_layouts: &groups[..used],
            immediate_size: 0,
        });
        let meshes = SceneBuffers::VERTEX_BUFFERS.map(Some);
        let regolith = [Some(Regolith::VERTEX_BUFFER)];
        let loose = [Some(Loose::VERTEX_BUFFER)];
        let buffers: &[_] = match vertex {
            "vertex" => &meshes,
            "placed_vertex" => &regolith,
            _ => &loose,
        };
        let is_cast = fragment == "casts";
        let targets = if is_cast {
            Vec::new()
        } else if kind.see_through {
            veil::targets(fragment)
        } else {
            vec![Some(COLOR_FORMAT.into())]
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(OPAQUE_PASS),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: if fragment == "shown" { SHOWS_HOW } else { &[] },
                    ..Default::default()
                },
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: (!kind.both_sides).then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!kind.see_through),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: (!is_cast || kind.holes).then_some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

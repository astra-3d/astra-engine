//! The engine inside of the editor: one world that shows the scene as it is edited, and
//! another one while the game runs. The game never touches what is edited.

use crate::eye::Eye;
use crate::over::{self, Backdrop, Over, Uploads};
use crate::{Project, look};
use astra::render::GpuFrame;
use astra_engine_client::app::{Resume, Suspend};
use astra_engine_client::ecs::query::QueryState;
use astra_engine_client::ecs::system::SystemState;
use astra_engine_client::math::Affine3A;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    self, Grounds, Hidden, Kinds, Picture, RegolithStats, SceneGem, Screen, Shows, Unfinished, wgpu,
};
use astra_engine_client::scene::{
    Child, FromScene, Meshes, Object, ObjectId, Opened, PartKinds, Patterns, SUN, SceneFile,
    SceneFileGem, Shown, Value, linear,
};
use astra_engine_client::script::{Controls, Notes, Saves, Sketch, SketchLine};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Whether the game runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    No,
    Yes,
    Paused,
}

/// What a view shows. Equal ones are not drawn again.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// None looks through the camera of the scene.
    pub eye: Option<Eye>,
    pub grid: bool,
    pub selected: Vec<ObjectId>,
    /// Goes up with every change of the world.
    pub shown: u32,
    pub shows: Shows,
    /// Goes up when the same is drawn once more, only finer.
    pub settles: u32,
    /// Whether it is measured.
    pub numbers: bool,
}

/// What the last picture has cost.
#[derive(Clone, Debug, Default)]
pub struct Counts {
    /// When each pass began and ended on the GPU, in milliseconds.
    pub passes: Vec<(&'static str, [f64; 2])>,
    pub regolith: RegolithStats,
}

type Make = Arc<dyn Fn() -> App + Send + Sync>;

pub struct Stage {
    make: Make,
    folder: PathBuf,
    scene: SceneFile,
    edit: Engine,
    play: Option<Engine>,
    /// What was clicked in the running game, and what was selected then.
    picked: Option<(Vec<ObjectId>, Entity)>,
    /// The scene is a single object without a sun of its own, so it gets some light.
    is_pattern: bool,
    uploads: Uploads,
    /// The last picture of the scene, and how often the same was asked for since.
    last: Option<Shot>,
    again: u32,
    /// Why there is no picture.
    trouble: Option<String>,
    /// Why the editor shows the scene without what the project has.
    pub broken: Option<String>,
}

pub struct Engine {
    pub app: App,
    /// What it draws with, once a window has given it something.
    gpu: Option<Gpu>,
    screen: Option<wgpu::Texture>,
    /// When it was measured last. Never, if it was not asked for yet.
    measured: Option<Instant>,
    passes: Vec<(&'static str, [f64; 2])>,
}
/// Measuring waits for the GPU, so it is not done in each frame.
const MEASURE: Duration = Duration::from_millis(500);
/// How many pictures of the same it takes at most until it is as fine as it can be.
const FINER: u32 = 300;

/// Runs something of the project, whose mistakes must not end the editor.
pub(crate) fn guard<R>(run: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|e| {
        let text = e.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| e.downcast_ref::<&str>().copied());
        text.unwrap_or("the game failed without saying why").into()
    })
}

/// Where lines are in a picture of this shape, as far as they are in front of the camera.
fn project(
    lines: &[SketchLine],
    camera: &Camera,
    (sector, transform): (Sector, Transform),
    width_by_height: f32,
) -> Vec<([[f32; 2]; 2], Hue)> {
    let eye = Position::new(sector, transform.translation);
    let back = transform.rotation.inverse();
    let spread = (camera.fov_y / 2.).tan();
    let near = camera.near.max(0.01);
    let place = |p: Vec3| {
        let far = -p.z * spread;
        [p.x / (far * width_by_height), p.y / far]
    };
    let seen = lines.iter().filter_map(|line| {
        let [a, b] = line.ends.map(|p| back * (p - eye));
        // Only the part in front of the eye can be drawn.
        let [far_a, far_b] = [-a.z - near, -b.z - near];
        let cut = |from: Vec3, to: Vec3, f: f32, t: f32| from.lerp(to, f / (f - t));
        let ends = match (far_a > 0., far_b > 0.) {
            (true, true) => [a, b],
            (true, false) => [a, cut(a, b, far_a, far_b)],
            (false, true) => [cut(a, b, far_a, far_b), b],
            (false, false) => return None,
        };
        Some((ends.map(place), line.color))
    });
    seen.collect()
}

impl Engine {
    fn new(make: &Make, scene: &SceneFile, folder: &Path) -> Result<Self, String> {
        guard(|| {
            let mut app = make();
            app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
            app.time_gems(true);
            app.init_resource::<Input>();
            app.insert_resource(Backdrop(linear([
                look::CANVAS.r,
                look::CANVAS.g,
                look::CANVAS.b,
            ])));
            render::configure(&mut app);
            app.build().map_err(|e| e.to_string())?;
            astra_engine_client::scene::show(app.world_mut(), scene, folder);
            Ok(Self {
                app,
                gpu: None,
                screen: None,
                measured: None,
                passes: vec![],
            })
        })?
    }
    /// One that runs like a game, with the gems of the project.
    pub fn playing(project: &Project, scene: &SceneFile) -> Result<Self, String> {
        let mut engine = Self::new(&project.app, scene, &project.folder)?;
        guard(|| engine.app.run_ticks(0))?.map_err(|e| e.to_string())?;
        Ok(engine)
    }
    /// Goes on for a time, or by one tick. False once it has ended itself.
    pub fn advance(&mut self, elapsed: Option<Duration>) -> Result<bool, String> {
        let app = &mut self.app;
        guard(|| {
            let tick = app.world().resource::<TickTime>().delta;
            // After a break it goes on where it was.
            let elapsed = elapsed.unwrap_or(tick).min(Duration::from_millis(250));
            if app.advance(elapsed).is_some() {
                return false;
            }
            let left = app.until_next_tick().as_secs_f32() / tick.as_secs_f32().max(1e-6);
            let world = app.world_mut();
            let speed = *world.resource::<GameSpeed>();
            let mut time = world.resource_mut::<FrameTime>();
            time.frame += 1;
            time.delta = speed.scale(elapsed);
            time.real = elapsed;
            time.fraction = (1. - left).clamp(0., 1.);
            world.run_schedule(Update);
            world.resource_mut::<Input>().end_frame();
            world.resource::<ExitRequest>().requested().is_none()
        })
    }
    /// Draws it as seen by an eye, or by its own camera.
    pub fn show(&mut self, frame: GpuFrame<'_>, eye: Option<Eye>) -> Result<(), String> {
        let own = frame.gpu;
        if self.gpu.as_ref().is_some_and(|g| g.device != own.device) {
            return Err("the GPU was lost".into());
        }
        if self.gpu.is_none() {
            let (instance, adapter) = (own.instance.clone(), own.adapter.clone());
            let (device, queue) = (own.device.clone(), own.queue.clone());
            let gpu = Gpu::shared(instance, adapter, device, queue).map_err(|e| e.to_string())?;
            guard(|| self.start(&gpu))?;
        }
        guard(|| self.draw(frame, eye, eye.is_none(), false))?
    }
    /// Without anything of the project, so that a scene can be edited even if that fails.
    fn bare(scene: &SceneFile, folder: &Path) -> Self {
        let make: Make = Arc::new(App::new);
        Self::new(&make, scene, folder).expect("the engine alone works")
    }
    fn first_camera(&mut self) -> Option<Entity> {
        let world = self.app.world_mut();
        let mut cameras: QueryState<Entity, With<Camera>> = world.query_filtered();
        cameras.iter(world).next()
    }
    fn start(&mut self, gpu: &Gpu) {
        let mut graph = RenderGraph::new(Picture::FORMAT);
        over::add_clear(&mut graph);
        self.app.insert_resource(gpu.clone()).insert_resource(graph);
        let world = self.app.world_mut();
        world.run_schedule(RenderStartup);
        world.resource_scope(|_, mut graph: Mut<RenderGraph>| over::add_passes(gpu, &mut graph));
        self.gpu = Some(gpu.clone());
    }
    fn draw(
        &mut self,
        frame: GpuFrame<'_>,
        eye: Option<Eye>,
        has_overlay: bool,
        has_numbers: bool,
    ) -> Result<(), String> {
        let gpu = self.gpu.clone().ok_or("there is no GPU")?;
        if has_numbers && self.measured.is_none() {
            let world = self.app.world_mut();
            world.resource_mut::<RenderGraph>().time_passes(&gpu);
        }
        let size = [frame.target.width, frame.target.height];
        let fits = |t: &&wgpu::Texture| [t.width(), t.height()] == size;
        let screen = self.screen.as_ref().filter(fits).cloned();
        let screen = screen.unwrap_or_else(|| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("editor view"),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: Picture::FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[Picture::FORMAT.remove_srgb_suffix()],
                texture_binding_view_dimension: None,
            })
        });
        self.screen = Some(screen.clone());
        let camera = self.first_camera();
        let world = self.app.world_mut();
        // The camera of the scene stands in for the eye, as everything asks for the first one.
        type Seen = (Camera, Sector, Transform);
        let mut before: Option<(Seen, Option<Smooth>)> = None;
        let mut elsewhere = None;
        let mut extra = None;
        if let Some(eye) = eye {
            match camera {
                Some(entity) => {
                    let mut entity = world.entity_mut(entity);
                    let old = entity.get_components::<(&Camera, &Sector, &Transform)>();
                    if let Ok((camera, sector, transform)) = old {
                        let seen = (*camera, *sector, *transform);
                        before = Some((seen, entity.get::<Smooth>().copied()));
                    }
                    entity.insert(eye.camera());
                    elsewhere = entity.take::<Elsewhere>();
                    if entity.contains::<Smooth>() {
                        entity.insert(Smooth::default());
                    }
                }
                None => extra = Some(world.spawn(eye.camera()).id()),
            }
        }
        world.insert_resource(Screen { size, has_overlay });
        world.run_schedule(Render);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let view = screen.create_view(&Default::default());
        let recorded = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
            graph.record(world, &gpu, &mut encoder, &view, size)
        });
        // Both hold the same bytes: colours as screens want them.
        encoder.copy_texture_to_texture(
            screen.as_image_copy(),
            frame.target.view.texture().as_image_copy(),
            extent(size),
        );
        // At once, as the next picture uses the same texture and buffers.
        gpu.queue.submit([encoder.finish()]);
        let is_old = |at: &Instant| at.elapsed() >= MEASURE;
        if has_numbers && self.measured.as_ref().is_none_or(is_old) {
            self.measured = Some(Instant::now());
            self.passes = world.resource::<RenderGraph>().times(&gpu);
        }
        if let (Some(entity), Some((seen, smooth))) = (camera, before) {
            let mut entity = world.entity_mut(entity);
            entity.insert(seen);
            if let Some(smooth) = smooth {
                entity.insert(smooth);
            }
            if let Some(elsewhere) = elsewhere {
                entity.insert(elsewhere);
            }
        }
        if let Some(entity) = extra {
            world.despawn(entity);
        }
        recorded.map_err(|e| e.to_string())?;
        Ok(())
    }
}
fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

impl Stage {
    pub fn new(project: &Project) -> Self {
        let scene = SceneFile::default();
        let folder = project.folder.clone();
        let mut broken = None;
        let edit = Engine::new(&project.app, &scene, &folder).unwrap_or_else(|e| {
            crate::log::say(crate::log::Level::ERROR, "editor", e.clone());
            broken = Some(e);
            Engine::bare(&scene, &folder)
        });
        Self {
            make: Arc::clone(&project.app),
            folder,
            scene,
            edit,
            play: None,
            is_pattern: false,
            uploads: Uploads::default(),
            picked: None,
            last: None,
            again: 0,
            trouble: None,
            broken,
        }
    }
    pub fn kinds(&self) -> PartKinds {
        self.edit.app.world().resource::<PartKinds>().clone()
    }
    /// The gems of the project, and how long each took in the last frame.
    pub fn gems(&self) -> Vec<(GemInfo, Duration)> {
        let app = &self.play.as_ref().unwrap_or(&self.edit).app;
        let times = app.world().get_resource::<GemTimes>();
        let time = |gem: &GemInfo| {
            let mut all = times.into_iter().flat_map(GemTimes::iter);
            all.find(|(g, _)| g == gem).map(|(_, t)| t)
        };
        let gems = app.gems().iter();
        gems.map(|g| (*g, time(g).unwrap_or_default())).collect()
    }
    /// Brings both worlds in step with the scene. What the game has moved stays where it is,
    /// unless it was edited.
    pub fn show(&mut self, scene: &SceneFile, is_pattern: bool) {
        if self.scene != *scene || self.is_pattern != is_pattern {
            self.is_pattern = is_pattern;
            self.bring(scene);
        }
    }
    /// Reads the files of objects again, as they may be others.
    pub fn refresh(&mut self) {
        for engine in [Some(&mut self.edit), self.play.as_mut()]
            .into_iter()
            .flatten()
        {
            if let Some(mut patterns) = engine.app.world_mut().get_resource_mut::<Patterns>() {
                patterns.forget();
            }
            if let Some(mut controls) = engine.app.world_mut().get_resource_mut::<Controls>() {
                controls.forget();
            }
        }
        if self.scene.has_links() {
            self.bring(&self.scene.clone());
        } else if let Some(mut shown) = self.edit.app.world_mut().get_resource_mut::<Shown>() {
            // Gems look at their files again.
            shown.set_changed();
        }
    }
    /// The scene with everything that comes from files of objects.
    fn full(&self) -> Arc<SceneFile> {
        let shown = self.edit.app.world().get_resource::<Shown>();
        shown.map(Shown::shared).unwrap_or_default()
    }
    fn bring(&mut self, scene: &SceneFile) {
        // A game that has gone on to another scene has none of these objects.
        let is_here = |e: &&mut Engine| {
            let shown = e.app.world().get_resource::<Shown>();
            shown.is_some_and(|s| *s.source() == self.scene)
        };
        let play = self.play.as_mut().filter(is_here);
        self.scene = scene.clone();
        for engine in [Some(&mut self.edit), play].into_iter().flatten() {
            let folder = &self.folder;
            let world = engine.app.world_mut();
            let shown = guard(|| astra_engine_client::scene::show(world, scene, folder));
            if let Err(e) = shown {
                crate::log::say(crate::log::Level::ERROR, "editor", e);
            }
        }
        self.light();
    }
    fn light(&mut self) {
        let has_sun = self.scene.objects().iter().any(|o| o.part(SUN).is_some());
        if self.is_pattern && !has_sun {
            self.edit.app.insert_resource(Sun::default());
        }
    }

    /// Starts the game. `path` is that of the scene in the project, or empty.
    pub fn play(&mut self, path: String) -> Result<(), String> {
        let mut engine = Engine::new(&self.make, &self.scene, &self.folder)?;
        // A game has the background that it has in its own window.
        engine.app.insert_resource(Backdrop([0.01, 0.012, 0.016]));
        // Playing in the editor must not touch what the finished game has saved.
        let saves = self.folder.join(".astra/save.json");
        engine.app.insert_resource(Saves::at(saves));
        engine.app.insert_resource(Opened(path));
        engine.app.init_resource::<Sketch>();
        engine.app.init_resource::<Notes>();
        guard(|| engine.app.run_ticks(0))?.map_err(|e| e.to_string())?;
        self.play = Some(engine);
        self.picked = None;
        Ok(())
    }
    /// Listens to what is selected in the running game, and to everything that it is inside of.
    pub fn watch(&mut self, selected: &[ObjectId]) {
        let Some(play) = &mut self.play else { return };
        let world = play.app.world_mut();
        let picked = self.picked.as_ref();
        let picked = picked.filter(|(then, _)| then.as_slice() == selected);
        let own = match picked {
            Some((_, entity)) => vec![*entity],
            None => {
                let shown = world.get_resource::<Shown>();
                selected
                    .iter()
                    .filter_map(|id| shown?.entity(*id))
                    .collect()
            }
        };
        let mut watched = vec![];
        for entity in own.into_iter().rev() {
            let mut next = Some(entity);
            while let Some(entity) = next.filter(|e| !watched.contains(e)) {
                watched.push(entity);
                next = world.get::<Child>(entity).map(Child::parent);
            }
        }
        if let Some(mut notes) = world.get_resource_mut::<Notes>() {
            notes.watch(watched);
        }
    }
    /// What the watched one says about itself in the running game, after its name.
    pub fn thoughts(&self) -> Option<(String, Vec<(String, String)>)> {
        let world = self.play.as_ref()?.app.world();
        let notes = world.get_resource::<Notes>()?;
        let mut all = notes.watched().iter().map(|who| (who, notes.of(*who)));
        let (who, said) = all.find(|(_, said)| !said.is_empty())?;
        let name = world.get::<Name>(*who).map_or("Somebody", Name::as_str);
        Some((name.to_owned(), said))
    }
    /// Finds what is at a place in the picture of the running game, from -1 to 1, and watches it.
    /// Gives the object of the scene to which it belongs, if there is one.
    pub fn pick(&mut self, [x, y]: [f32; 2], width_by_height: f32) -> Option<ObjectId> {
        let play = self.play.as_mut()?;
        let camera = play.first_camera()?;
        let world = play.app.world_mut();
        let own = world.entity(camera);
        let (mut camera, mut sector, mut eye) = own
            .get_components::<(&Camera, &Sector, &Transform)>()
            .ok()?;
        if let Some(other) = own.get::<Elsewhere>() {
            (camera, sector, eye) = (&other.camera, &other.sector, &other.transform);
        }
        let spread = (camera.fov_y / 2.).tan();
        let way = eye.rotation * Vec3::new(x * spread * width_by_height, y * spread, -1.);
        let (from, sector) = (eye.translation, *sector);
        let all = world.query::<(Entity, &Sector, &Transform)>();
        let world = play.app.world();
        let meshes = world.get_resource::<Meshes>()?;
        let mut best: Option<(f32, Entity)> = None;
        for (entity, own, transform) in all.iter_manual(world) {
            let Some(mesh) = meshes.shape(entity) else {
                continue;
            };
            let corners = mesh.vertices.iter().map(|v| Vec3::from(v.position));
            let around = |[a, b]: [Vec3; 2], p: Vec3| [a.min(p), b.max(p)];
            let [low, high] = corners.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], around);
            // In the space of the mesh, its box is straight.
            let place = own.way_from(sector) + transform.translation;
            let back = transform.rotation.inverse();
            let scale = transform.scale;
            let (from, way) = (back * (from - place) / scale, back * way / scale);
            let (a, b) = ((low - from) / way, (high - from) / way);
            let near = a.min(b).max_element();
            let far = a.max(b).min_element();
            // The camera can be inside of something large, such as the sky.
            if near > 0. && near <= far && best.is_none_or(|(least, _)| near < least) {
                best = Some((near, entity));
            }
        }
        let (_, entity) = best?;
        let shown = world.get_resource::<Shown>()?;
        let objects = shown.file().objects().iter().map(|o| o.id);
        let known: Vec<_> = objects
            .filter_map(|id| Some((shown.entity(id)?, id)))
            .collect();
        let mut next = Some(entity);
        let mut found = None;
        while let Some(at) = next.filter(|_| found.is_none()) {
            let own = known.iter().find(|(e, _)| *e == at);
            found = own.map(|(_, id)| shown.origin(*id));
            next = world.get::<Child>(at).map(Child::parent);
        }
        self.picked = Some((found.into_iter().collect(), entity));
        found
    }
    pub fn stop(&mut self) {
        // What the game does when it ends may fail too.
        if let Some(play) = self.play.take()
            && let Err(e) = guard(move || {
                let mut play = play;
                astra_engine_client::script::end(play.app.world_mut());
            })
        {
            crate::log::say(crate::log::Level::ERROR, "editor", e);
        }
    }
    /// The lines that scripts of the running game draw, as places in a picture of this shape: -1
    /// to 1 from left to right and from bottom to top.
    pub fn sketch(&mut self, width_by_height: f32) -> Vec<([[f32; 2]; 2], Hue)> {
        let Some(play) = &mut self.play else {
            return vec![];
        };
        let Some(camera) = play.first_camera() else {
            return vec![];
        };
        let world = play.app.world();
        let entity = world.entity(camera);
        let Ok((mut camera, sector, transform)) =
            entity.get_components::<(&Camera, &Sector, &Transform)>()
        else {
            return vec![];
        };
        // The camera is drawn between two ticks.
        let mut at = (*sector, *transform);
        if let Some(smooth) = entity.get::<Smooth>() {
            at = smooth.seen(at, world.resource::<FrameTime>().fraction);
        }
        if let Some(other) = entity.get::<Elsewhere>() {
            (camera, at) = (&other.camera, (other.sector, other.transform));
        }
        let lines = world.get_resource::<Sketch>().map(Sketch::lines);
        project(&lines.unwrap_or_default(), camera, at, width_by_height)
    }
    /// The same for the scene that is edited, where no script runs.
    pub fn sketch_scene(
        &mut self,
        eye: Eye,
        selected: &[ObjectId],
        width_by_height: f32,
    ) -> Vec<([[f32; 2]; 2], Hue)> {
        let world = self.edit.app.world_mut();
        let shown = world.get_resource::<Shown>();
        let selected = selected.iter().filter_map(|id| shown?.entity(*id));
        let selected = selected.collect();
        world.get_resource_or_init::<Sketch>().selected = selected;
        if let Err(e) = guard(|| astra_engine_client::script::sketch_still(world)) {
            crate::log::say(crate::log::Level::ERROR, "editor", e);
        }
        let (camera, sector, transform) = eye.camera();
        let lines = world.resource::<Sketch>().lines();
        project(&lines, &camera, (sector, transform), width_by_height)
    }
    /// Tells the game that it waits, or that it goes on.
    pub fn hold(&mut self, waits: bool) {
        let Some(play) = &mut self.play else { return };
        let world = play.app.world_mut();
        // Most games have nothing to do then, and no such schedule.
        let told = guard(|| {
            _ = if waits {
                world.try_run_schedule(Suspend)
            } else {
                world.try_run_schedule(Resume)
            };
        });
        if let Err(e) = told {
            crate::log::say(crate::log::Level::ERROR, "editor", e);
        }
    }
    /// Lets the game go on for a time, or by one tick. False once it has ended itself.
    pub fn advance(&mut self, elapsed: Option<Duration>) -> Result<bool, String> {
        let Some(play) = &mut self.play else {
            return Ok(true);
        };
        play.advance(elapsed)
    }
    /// The world of the scene that is edited.
    pub fn edited(&mut self) -> &mut World {
        self.edit.app.world_mut()
    }
    /// The world of the game that runs.
    pub fn playing(&mut self) -> Option<&mut World> {
        Some(self.play.as_mut()?.app.world_mut())
    }
    /// What the player does, while a game runs.
    pub fn input(&mut self, feed: impl FnOnce(&mut Input)) {
        if let Some(play) = &mut self.play {
            feed(&mut play.app.world_mut().resource_mut::<Input>());
        }
    }
    /// Whether the game view has something to look through.
    pub fn has_camera(&mut self) -> bool {
        let engine = self.play.as_mut().unwrap_or(&mut self.edit);
        engine.first_camera().is_some()
    }
    /// What the last picture of the scene or of the game has cost.
    pub fn counts(&self, is_game: bool) -> Counts {
        let engine = self.play.as_ref().filter(|_| is_game);
        let engine = engine.unwrap_or(&self.edit);
        let regolith = engine.app.world().get_resource::<RegolithStats>();
        Counts {
            passes: engine.passes.clone(),
            regolith: regolith.copied().unwrap_or_default(),
        }
    }
    /// Whether the same picture of the scene would be finer, or its numbers newer, if it was
    /// drawn again. Regolith models adapt from one picture to the next. Each time it is asked
    /// counts, so this ends even if the scene is behind another panel and is not drawn at all.
    pub fn is_settling(&mut self) -> bool {
        let counts = self.counts(false).regolith;
        let is_rough = counts.mesh_bytes > 0 && (self.again < 8 || !counts.is_settled);
        // Shaders of materials are made while the picture is shown already.
        let world = self.edit.app.world();
        let kinds = world.get_resource::<Kinds>().zip(world.get_resource());
        let waits = kinds.is_some_and(|(kinds, scene)| !kinds.is_ready(scene));
        let loads = world.get_resource::<Unfinished>();
        let waits = waits || loads.is_some_and(|loads| !loads.is_empty());
        let goes_on = self.last.is_some() && (is_rough || waits) && self.again < FINER;
        self.again += u32::from(goes_on);
        goes_on
    }
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    /// Draws a view into a frame of the window.
    pub fn draw(&mut self, shot: &Shot, frame: GpuFrame<'_>) {
        let drawn = self.try_draw(shot, frame);
        if let Err(e) = &drawn
            && self.trouble.as_ref() != Some(e)
        {
            crate::log::say(crate::log::Level::ERROR, "editor", e.clone());
        }
        self.trouble = drawn.err();
    }
    fn try_draw(&mut self, shot: &Shot, frame: GpuFrame<'_>) -> Result<(), String> {
        if shot.eye.is_some() {
            let same = Some(Shot {
                settles: 0,
                ..shot.clone()
            });
            if self.last != same {
                self.again = 0;
            }
            self.last = same;
        }
        let own = frame.gpu;
        let is_new = |e: &Engine| e.gpu.as_ref().is_none_or(|g| g.device != own.device);
        let is_lost = |e: &Engine| e.gpu.as_ref().is_some_and(|g| g.device != own.device);
        if is_lost(&self.edit) {
            // Meshes on another device cannot be moved, so everything is made again.
            self.edit = Engine::new(&self.make, &self.scene, &self.folder)?;
            self.uploads = Uploads::default();
            self.light();
        }
        if self.play.as_ref().is_some_and(is_lost) {
            return Err("the GPU was lost, so the game has to be started again".into());
        }
        let full = self.full();
        let engine = match (&shot.eye, &mut self.play) {
            (None, Some(play)) => play,
            _ => &mut self.edit,
        };
        if is_new(engine) {
            let (instance, adapter) = (own.instance.clone(), own.adapter.clone());
            let (device, queue) = (own.device.clone(), own.queue.clone());
            let gpu = Gpu::shared(instance, adapter, device, queue).map_err(|e| e.to_string())?;
            guard(|| engine.start(&gpu))?;
        }
        if let (Some(eye), Some(gpu)) = (shot.eye, engine.gpu.clone()) {
            let size = [frame.target.width, frame.target.height];
            let ids = full.with_children(&shot.selected);
            let world = engine.app.world_mut();
            let shapes = ids.iter().filter_map(|id| {
                let entity = world.get_resource::<Shown>()?.entity(*id)?;
                let mesh = world.get_resource::<Meshes>()?.shape(entity)?;
                Some((Arc::clone(mesh), full.in_world(*id)))
            });
            let shapes: Vec<(Arc<Mesh>, Affine3A)> = shapes.collect();
            let over = Over::new(&gpu, &mut self.uploads, eye, size, shot.grid, &shapes);
            world.insert_resource(over);
        } else {
            engine.app.world_mut().remove_resource::<Over>();
        }
        // Over the scene it would be in the way, except while somebody works on it.
        let mut chosen = shot.selected.iter().filter_map(|id| self.scene.get(*id));
        let has_overlay =
            shot.eye.is_none() || chosen.any(|o| crate::hands::is_interface(&self.scene, o));
        if shot.eye.is_some() || self.play.is_none() {
            self.open_menus(&shot.selected);
        }
        let engine = match (&shot.eye, &mut self.play) {
            (None, Some(play)) => play,
            _ => &mut self.edit,
        };
        engine.app.insert_resource(shot.shows);
        guard(|| engine.draw(frame, shot.eye, has_overlay, shot.numbers))?
    }

    /// Shows those parts of the interface that a game begins without only while they, or something
    /// inside of them, are selected. Otherwise all menus would lie on top of each other.
    fn open_menus(&mut self, selected: &[ObjectId]) {
        let is_closed = |o: &&Object| {
            let place = o.part(crate::hands::PLACE);
            place.is_some_and(|p| p.settings.get("hidden") == Some(&Value::Switch(true)))
        };
        let world = self.edit.app.world_mut();
        for object in self.scene.objects().iter().filter(is_closed) {
            let above = |id: &ObjectId| self.scene.get(*id)?.parent;
            let mut ways = selected.iter();
            let is_open = ways.any(|id| {
                std::iter::successors(Some(*id), above)
                    .take(64)
                    .any(|id| id == object.id)
            });
            let entity = world.get_resource::<Shown>();
            let Some(entity) = entity.and_then(|s| s.entity(object.id)) else {
                continue;
            };
            let is_hidden = world.get::<Hidden>(entity).is_some();
            if is_open && is_hidden {
                world.entity_mut(entity).remove::<Hidden>();
            } else if !is_open && !is_hidden {
                world.entity_mut(entity).insert(Hidden);
            }
        }
    }

    /// Lines that the parts of an object want to show, seen from its place.
    pub fn outlines(&self, id: ObjectId) -> Vec<(&'static str, Vec<Vec<Vec3>>)> {
        let full = self.full();
        let world = self.edit.app.world();
        let entity = world.get_resource::<Shown>().and_then(|s| s.entity(id));
        let (Some(entity), Some(object)) = (entity, full.get(id)) else {
            return vec![];
        };
        let kinds = world.resource::<PartKinds>().iter();
        let own = kinds.filter(|k| object.part(k.key).is_some_and(|p| !p.off));
        own.map(|k| (k.key, k.outline(world, entity))).collect()
    }
    /// Asks or changes something in the world of the editor, with the entity of an object.
    pub fn in_scene<R>(
        &mut self,
        id: ObjectId,
        ask: impl FnOnce(&mut World, Entity) -> R,
    ) -> Option<R> {
        let world = self.edit.app.world_mut();
        let entity = world.get_resource::<Shown>()?.entity(id)?;
        Some(ask(world, entity))
    }
    /// The object that a ray meets first, and how far away.
    pub fn cast(&mut self, from: Vec3, way: Vec3) -> Option<(ObjectId, f32)> {
        let world = self.edit.app.world_mut();
        // Lamps and cameras are not in there. Whoever asks knows about them.
        self.edit.gpu.as_ref()?;
        let mut picker = SystemState::<Picker>::new(world);
        let from = Position::new(Sector::ORIGIN, from);
        let mesh = picker.get(world).ok()?.cast(from, way, 1e6);
        let ground = Grounds::cast(world, from, way, 1e6);
        let both = mesh.into_iter().chain(ground);
        let hit = both.min_by(|a, b| a.distance.total_cmp(&b.distance))?;
        let id = world.get::<FromScene>(hit.entity)?.0;
        // What comes from the file of an object is selected as that object.
        let id = world.resource::<Shown>().origin(id);
        Some((id, hit.distance))
    }
    /// The same for ground that is not a mesh, through everything else.
    pub fn cast_ground(&mut self, from: Vec3, way: Vec3) -> Option<(ObjectId, f32)> {
        let world = self.edit.app.world();
        let from = Position::new(Sector::ORIGIN, from);
        let hit = Grounds::cast(world, from, way, 1e6)?;
        let id = world.get::<FromScene>(hit.entity)?.0;
        Some((world.resource::<Shown>().origin(id), hit.distance))
    }
    /// How high ground that is not a mesh is at a place.
    pub fn ground(&self, at: Vec3) -> Option<f32> {
        const ABOVE: f32 = 2e4;
        let from = Position::new(Sector::ORIGIN, at + Vec3::Y * ABOVE);
        let hit = Grounds::cast(self.edit.app.world(), from, Vec3::NEG_Y, ABOVE * 2.0)?;
        Some(at.y + ABOVE - hit.distance)
    }
    /// Two corners around these objects with everything inside of them, or around all.
    pub fn bounds(&self, ids: Option<&[ObjectId]>) -> [Vec3; 2] {
        let full = self.full();
        let world = self.edit.app.world();
        let ids = ids.map(|ids| full.with_children(ids));
        let mut all: Option<[Vec3; 2]> = None;
        for branch in full.tree() {
            let id = branch.object.id;
            if ids.as_ref().is_some_and(|ids| !ids.contains(&id)) {
                continue;
            }
            let entity = world.get_resource::<Shown>().and_then(|s| s.entity(id));
            let meshes = world.get_resource::<Meshes>();
            let mesh = entity.and_then(|e| meshes?.shape(e));
            let [mut low, mut high] = [Vec3::from(branch.world.translation); 2];
            if let Some(mesh) = mesh {
                let corners = mesh.vertices.iter().map(|v| Vec3::from(v.position));
                let around = |[a, b]: [Vec3; 2], p: Vec3| [a.min(p), b.max(p)];
                let [a, b] = corners.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], around);
                for i in 0..8 {
                    let pick = |bit: i32| if i & bit == 0 { 0. } else { 1. };
                    let corner = a + (b - a) * Vec3::new(pick(1), pick(2), pick(4));
                    let corner = branch.world.transform_point3(corner);
                    if corner.is_finite() {
                        (low, high) = (low.min(corner), high.max(corner));
                    }
                }
            } else if ids.is_none() && !branch.object.parts.is_empty() {
                // A sun far above would make everything else small.
                continue;
            }
            all = Some(all.map_or([low, high], |[a, b]| [a.min(low), b.max(high)]));
        }
        let [low, high] = all.unwrap_or([Vec3::splat(-3.), Vec3::splat(3.)]);
        // Something small, or nothing, is not looked at from inside.
        let more = Vec3::splat((0.5 - low.distance(high) / 2.).max(0.));
        [low - more, high + more]
    }
}

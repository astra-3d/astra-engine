//! Panels that gems bring along, and what the editor does for them.

use crate::dock::Pane;
use crate::document::Document;
use crate::eye::Eye;
use crate::lens::Lens;
use crate::look::{self, Icon};
use crate::over::Backdrop;
use crate::stage::{Engine, Running, guard};
use crate::{Project, log};
use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, batch, signal, untrack};
use astra::render::GpuFrame;
use astra::ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};
use astra::viewport::Viewport;
use astra::{Point, PointerButton, Rect};
use astra_engine_client::prelude::{App, Entity, Vec3, World};
use astra_engine_client::scene::{ObjectId, SceneFile, Shown, Value, linear};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Body = Arc<dyn Fn(Desk) -> Element + Send + Sync>;

/// Where a panel is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Home {
    /// In a tab among the others.
    Dock,
    /// In place of all others.
    Screen,
    /// In the scene, while its mode is on.
    Mode,
}

/// A panel of the window that is not the editor's own, see [`Project::panel`].
#[derive(Clone)]
pub struct Panel {
    pub(crate) name: &'static str,
    pub(crate) icon: Icon,
    pub(crate) opens: &'static [&'static str],
    pub(crate) home: Home,
    /// The kind of part that its mode is for, if it is for one.
    pub(crate) part: Option<&'static str>,
    pub(crate) body: Body,
}

impl Panel {
    /// A panel with a name that no other one has. `body` makes what is in it, once for each
    /// window. It is not seen at first, so that dear things should wait until they are drawn.
    pub fn new(
        name: &'static str,
        icon: Icon,
        body: impl Fn(Desk) -> Element + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            icon,
            opens: &[],
            home: Home::Dock,
            part: None,
            body: Arc::new(body),
        }
    }

    /// The panel fills the window, below a tab for each file that is open in it. That is for work
    /// that needs room and not the scene, such as graphs.
    #[must_use]
    pub fn own_screen(mut self) -> Self {
        self.home = Home::Screen;
        self
    }

    /// The panel is a mode of the scene, such as painting. It has a button above the scene, and is
    /// seen beside it only while the mode is on. See [`Desk::is_on`].
    #[must_use]
    pub fn mode(mut self) -> Self {
        self.home = Home::Mode;
        self
    }

    /// The panel is a [`mode`](Self::mode) for a kind of part, such as paint. Its button is not
    /// above the scene, but beside the name of that part in the inspector.
    #[must_use]
    pub fn mode_of(mut self, part: &'static str) -> Self {
        self.part = Some(part);
        self.mode()
    }

    /// Files with these endings open in the panel, instead of in a program for code. The panel
    /// gets them from [`Desk::file`].
    #[must_use]
    pub fn opens(mut self, endings: &'static [&'static str]) -> Self {
        self.opens = endings;
        self
    }
}

/// What a panel can ask the editor, and tell it. Copies are the same desk.
///
/// Whatever says that something is followed is a signal of Astra: a widget that asks for it is
/// drawn again when it changes.
#[derive(Clone, Copy)]
pub struct Desk {
    pub(crate) document: Document,
    pub(crate) name: &'static str,
}

impl Desk {
    /// The folder of the project.
    pub fn folder(self) -> PathBuf {
        self.document.files.get_untracked().folder.clone()
    }

    /// The file that is open in the panel, by its path in the project. It is followed, and the
    /// same one is still open when the editor starts again.
    pub fn file(self) -> Option<String> {
        let opened = self.document.layout.opened;
        opened.with(|all| all.get(self.name).cloned())
    }

    /// Opens another file in the panel, or none, and brings the panel to the front.
    pub fn open(self, path: Option<&str>) {
        batch(|| {
            self.document.layout.set_file(self.name, path);
            if path.is_some() {
                self.document.layout.show(Pane::Own(self.name));
            }
        });
    }

    /// Opens a file of the project in the program that the user writes code with.
    pub fn open_code(self, path: &str) {
        self.document.open_code(&self.folder().join(path), 1);
    }

    /// The files of the project with one of these endings. They are followed.
    pub fn files(self, endings: &[&str]) -> Vec<String> {
        let _ = self.document.files_round.get();
        self.document.files.get_untracked().with_endings(endings)
    }

    /// Writes a file of the project. A crash in the middle leaves the old one as it was.
    ///
    /// # Errors
    ///
    /// Says why it could not be written, or that the path leads out of the project.
    pub fn write(self, path: &str, text: &str) -> Result<(), String> {
        self.write_bytes(path, text.as_bytes())
    }

    /// The same for a file that is not a text.
    ///
    /// # Errors
    ///
    /// Says why it could not be written, or that the path leads out of the project.
    pub fn write_bytes(self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let parts = Path::new(path).components();
        let is_inside = parts
            .into_iter()
            .all(|p| matches!(p, std::path::Component::Normal(_)));
        if !is_inside {
            return Err(format!("{path} is not in the project"));
        }
        let full = self.folder().join(path);
        if let Some(folder) = full.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        crate::files::write(&full, bytes)?;
        let files = self.document.files.get_untracked();
        files.look();
        Ok(())
    }

    /// Says something in the bar at the bottom, until something else happens.
    pub fn tell(self, text: impl Into<String>) {
        self.document.tell(text);
    }

    /// Writes a mistake into the console.
    pub fn complain(self, text: impl Into<String>) {
        log::say(log::Level::ERROR, "editor", text.into());
    }

    /// The object that is selected in the scene, the last one of several. It is followed.
    pub fn selected(self) -> Option<ObjectId> {
        self.document.selection.with(|all| all.last().copied())
    }

    /// The scene that is edited. It is followed.
    pub fn scene(self) -> std::rc::Rc<SceneFile> {
        self.document.scene()
    }

    /// The setting of a part of an object, also if it comes from a file of an object. None if
    /// the object has no such part, or the setting is as in the beginning. It is followed.
    pub fn setting(self, object: ObjectId, part: &str, key: &str) -> Option<Value> {
        let object = self.document.object(object)?;
        object.part(part)?.settings.get(key).cloned()
    }

    /// The first object of the scene for which something is so, with its parts. It is followed.
    pub fn find(self, mut is: impl FnMut(Self, ObjectId) -> bool) -> Option<ObjectId> {
        let scene = self.document.scene();
        let mut ids = scene.objects().iter().map(|o| o.id);
        ids.find(|id| is(self, *id))
    }

    /// Whether a game runs or waits. It is followed.
    pub fn is_playing(self) -> bool {
        self.document.running.get() != Running::No
    }

    /// Goes up with each frame of the game. It is followed.
    pub fn frames(self) -> u32 {
        self.document.frames.get()
    }

    /// Asks or changes something in the game that runs, with the entity that an object of the
    /// scene has become. None if there is no game, or no such object in it. No signal may be set
    /// inside.
    pub fn playing<R>(
        self,
        object: ObjectId,
        ask: impl FnOnce(&mut World, Entity) -> R,
    ) -> Option<R> {
        self.document.stage(|stage| {
            let world = stage.playing()?;
            let entity = world.get_resource::<Shown>()?.entity(object)?;
            Some(ask(world, entity))
        })
    }

    /// Asks something in the world of the scene that is edited, such as what the gems and scripts
    /// of the project have added to it. It is there without a game too. No signal may be set
    /// inside.
    pub fn edited<R>(self, ask: impl FnOnce(&mut World) -> R) -> R {
        self.document.stage(|stage| ask(stage.edited()))
    }

    /// The same for everything in the game that runs.
    pub fn game<R>(self, ask: impl FnOnce(&mut World) -> R) -> Option<R> {
        self.document.stage(|stage| stage.playing().map(ask))
    }
}

/// A small game of its own in a panel, such as a character that shows a movement. It is made
/// with the gems of the project, once somebody sees it, and runs while it is seen. Copies show
/// the same.
#[derive(Clone)]
pub struct Preview {
    desk: Desk,
    inner: Arc<Mutex<Inner>>,
    eye: Signal<Eye>,
    round: Signal<u32>,
    /// Whether time goes on.
    runs: Signal<bool>,
    /// It is seen by its own camera, and not by the eye.
    through: Signal<bool>,
    /// One can walk around in it, and not only around what is shown.
    free: Signal<bool>,
}

struct Inner {
    project: Project,
    scene: SceneFile,
    engine: Option<Engine>,
    trouble: Option<String>,
}

impl Inner {
    /// Makes the engine if there is none. A scene that cannot be shown is tried only once.
    fn engine(&mut self) -> Option<&mut Engine> {
        if self.engine.is_none() && self.trouble.is_none() {
            match Engine::playing(&self.project, &self.scene) {
                Ok(mut engine) => {
                    let ground = look::CANVAS;
                    let ground = linear([ground.r, ground.g, ground.b]);
                    engine.app.insert_resource(Backdrop(ground));
                    self.engine = Some(engine);
                }
                Err(e) => self.fail(e),
            }
        }
        self.engine.as_mut()
    }
    fn fail(&mut self, why: String) {
        log::say(log::Level::ERROR, "editor", why.clone());
        self.engine = None;
        self.trouble = Some(why);
    }
    fn draw(&mut self, eye: Option<Eye>, frame: GpuFrame<'_>) {
        let Some(engine) = self.engine() else { return };
        if let Err(e) = engine.show(frame, eye) {
            self.fail(e);
        }
    }
}

impl Preview {
    /// Shows a scene in a panel. `prepare` can add systems and gems to its app, after those of
    /// the project.
    pub fn new(
        desk: Desk,
        scene: SceneFile,
        prepare: impl Fn(&mut App) + Send + Sync + 'static,
    ) -> Self {
        let mut project = (*desk.document.project.get_untracked()).clone();
        let make = Arc::clone(&project.app);
        project.app = Arc::new(move || {
            let mut app = make();
            prepare(&mut app);
            app
        });
        Self {
            desk,
            inner: Arc::new(Mutex::new(Inner {
                project,
                scene,
                engine: None,
                trouble: None,
            })),
            eye: signal(Eye::framing([
                Vec3::new(-0.6, 0., -0.6),
                Vec3::new(0.6, 1.9, 0.6),
            ])),
            round: signal(0),
            runs: signal(true),
            through: signal(false),
            free: signal(false),
        }
    }

    fn inner<R>(&self, ask: impl FnOnce(&mut Inner) -> R) -> R {
        ask(&mut self.inner.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Begins again with another scene.
    pub fn show(&self, scene: SceneFile) {
        self.inner(|inner| {
            inner.scene = scene;
            inner.engine = None;
            inner.trouble = None;
        });
        self.redraw();
    }

    /// Goes on with another version of its scene: only what is different changes.
    pub fn update(&self, scene: SceneFile) {
        self.inner(|inner| {
            if inner.scene == scene {
                return;
            }
            if inner.engine.is_none() {
                inner.trouble = None;
            }
            if let Some(engine) = &mut inner.engine {
                let folder = inner.project.folder.clone();
                let world = engine.app.world_mut();
                let shown = guard(|| astra_engine_client::scene::show(world, &scene, &folder));
                if let Err(e) = shown {
                    inner.fail(e);
                }
            }
            inner.scene = scene;
        });
        self.redraw();
    }

    /// Asks or changes something in its world. None as long as nobody has seen it, or if it
    /// cannot be shown. No signal may be set inside.
    pub fn world<R>(&self, ask: impl FnOnce(&mut World) -> R) -> Option<R> {
        self.inner(|i| i.engine.as_mut().map(|e| ask(e.app.world_mut())))
    }

    /// Why it cannot be shown.
    pub fn trouble(&self) -> Option<String> {
        self.inner(|i| i.trouble.clone())
    }

    /// Goes up whenever it has gone on. It is followed.
    pub fn round(&self) -> u32 {
        self.round.get()
    }

    /// Draws it again, after something was changed in its world.
    pub fn redraw(&self) {
        self.round.update(|r| *r = r.wrapping_add(1));
    }

    /// Whether time goes on in it. It is followed.
    pub fn runs(&self) -> bool {
        self.runs.get()
    }

    /// Lets time go on, or stand still.
    pub fn run(&self, runs: bool) {
        self.runs.set_if_changed(runs);
    }

    /// Lets it go on by some time, also if it stands still.
    pub fn advance(&self, elapsed: Duration) {
        self.inner(|inner| {
            if let Some(Err(e)) = inner.engine().map(|e| e.advance(Some(elapsed))) {
                inner.fail(e);
            }
        });
        self.redraw();
    }

    /// Whether it is seen by the camera of its own world, and not by the eye. It is followed.
    pub fn is_through(&self) -> bool {
        self.through.get()
    }

    /// Sees it by the camera of its own world, or by the eye that the pointer moves.
    pub fn look_through(&self, through: bool) {
        self.through.set_if_changed(through);
    }

    /// Lets one walk around in a whole scene: the right button looks around, the middle one or
    /// Shift moves along, and the wheel goes on.
    pub fn walk(&self) {
        self.free.set(true);
    }

    /// Where the eye is. It is followed.
    pub fn eye(&self) -> Eye {
        self.eye.get()
    }

    /// Puts the eye somewhere.
    pub fn set_eye(&self, eye: Eye) {
        self.eye.set_if_changed(eye);
    }

    /// Moves what is looked at to a place, and leaves the angle and the distance.
    pub fn look_at(&self, place: Vec3) {
        if untrack(|| self.eye.get().target) != place && place.is_finite() {
            self.eye.update(|eye| eye.target = place);
        }
    }

    /// How it is seen in a part of the window, for what is drawn over it. It is followed.
    pub fn lens(&self, area: Rect) -> Lens {
        Lens {
            eye: self.eye.get(),
            area,
        }
    }

    /// Looks at a whole box from ahead, a little from the side.
    pub fn frame(&self, corners: [Vec3; 2]) {
        self.eye.set(Eye {
            // What is ahead of a model is -Z.
            yaw: std::f32::consts::PI - 0.45,
            pitch: 0.12,
            ..Eye::framing(corners)
        });
    }

    /// The picture. One can go around it with the pointer and nearer with the wheel. `each` is
    /// called after each step in time.
    pub fn element(&self, name: &str, each: impl Fn(&Self) + 'static) -> Element {
        let (eye, round, runs) = (self.eye, self.round, self.runs);
        let (through, free) = (self.through, self.free);
        let inner = Arc::clone(&self.inner);
        let mut held: Option<(Point, PointerButton)> = None;
        let picture = Viewport::new(
            name,
            move |_| ((!through.get()).then(|| eye.get()), round.get()),
            move |(eye, _): &(Option<Eye>, u32), frame: GpuFrame<'_>| {
                let mut inner = inner.lock().unwrap_or_else(PoisonError::into_inner);
                inner.draw(*eye, frame);
            },
        )
        .on_event(move |cx, event| {
            let is_free = free.get_untracked();
            match event {
                Event::PointerDown {
                    position, button, ..
                } if *button != PointerButton::Middle || is_free => {
                    held = Some((*position, *button));
                }
                Event::PointerMove { position } => {
                    let Some((from, button)) = held else {
                        return Propagation::Continue;
                    };
                    held = Some((*position, button));
                    let by = *position - from;
                    let along = button == PointerButton::Middle || cx.modifiers().shift;
                    let high = cx.rect().height().max(1.);
                    eye.update(|e| match button {
                        _ if is_free && along => e.pan(by.x / high, by.y / high),
                        PointerButton::Secondary if is_free => {
                            e.look(-by.x * 0.004, by.y * 0.004);
                        }
                        _ => e.orbit(-by.x * 0.008, by.y * 0.008),
                    });
                }
                Event::PointerUp { .. } | Event::WindowFocusLost => held = None,
                Event::Scroll { delta, .. } => {
                    let steps = delta.zoom_steps();
                    eye.update(|e| {
                        e.zoom(steps);
                        let most = if is_free { 5000. } else { 60. };
                        e.distance = e.distance.clamp(0.4, most);
                    });
                }
                _ => return Propagation::Continue,
            }
            Propagation::Stop
        });
        let goes = Goes {
            preview: self.clone(),
            runs,
            each: Box::new(each),
            time: None,
        };
        Element::new(goes).child(picture)
    }

    /// The desk that it was made with.
    pub fn desk(&self) -> Desk {
        self.desk
    }
}

/// Lets time go on in a preview while it is seen.
struct Goes {
    preview: Preview,
    runs: Signal<bool>,
    each: Box<dyn Fn(&Preview)>,
    time: Option<Duration>,
}
impl Widget for Goes {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.runs.get() && !cx.rect().is_empty() {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let Event::AnimationFrame { elapsed } = event else {
            return Propagation::Continue;
        };
        if !self.runs.get_untracked() || cx.rect().is_empty() {
            self.time = None;
            return Propagation::Stop;
        }
        let before = self.time.replace(*elapsed).unwrap_or(*elapsed);
        // After a break it goes on where it was.
        let step = elapsed.saturating_sub(before);
        self.preview.advance(step.min(Duration::from_millis(100)));
        (self.each)(&self.preview);
        cx.request_animation();
        Propagation::Stop
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}

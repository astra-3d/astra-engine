//! The editor of Astra Engine, as a library that each project builds with its own gems.
//!
//! # Owns
//!
//! The editor's window: the scene and the game, the objects and their parts, the files of the
//! project and the console. It is built with the [Astra](astra) GUI framework.
//!
//! # Does not own
//!
//! Widgets, which are Astra's. If something is hard to express with its public API, fix it in
//! Astra. Scene files and what becomes of them, which are
//! [`ae-scene`](astra_engine_client::scene)'s.
//!
//! # Use
//!
//! ```no_run
//! use astra_engine_client::prelude::*;
//! use ae_editor::Project;
//!
//! // Everything of the game but its window, which the editor has.
//! fn game() -> App {
//!     App::new()
//! }
//!
//! ae_editor::run(Project::new(".", game), None, Default::default())?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # How it works
//!
//! The scene that is edited is a [`SceneFile`]. One [`App`] shows it, and runs nothing but
//! drawing. Another one is made when somebody presses play, runs the whole game, and is thrown
//! away afterwards, so a game can never damage a scene.

mod bars;
mod build;
mod code;
mod console;
mod controls;
mod dock;
mod document;
mod eye;
mod files;
mod forms;
mod gems;
mod hands;
mod held;
mod hierarchy;
mod inspector;
mod keeper;
pub mod kit;
mod lens;
mod log;
mod look;
mod opened;
mod over;
mod panel;
mod parts;
mod project;
mod pull;
mod relay;
mod rows;
mod screens;
mod stage;
#[cfg(test)]
mod tests;
pub mod timeline;
mod view;
mod window;

use astra::app::{AppOptions, RunReport, WindowOptions};
use astra::reactive::Scope;
use astra::render::{GpuContext, GpuRequest, Renderer};
use astra::ui::{InputEvent, Ui};
use astra::{Key, PointerButton, Size};
use astra_engine_client::prelude::{App, Gpu};
use astra_engine_client::render::{WaitsForKinds, wgpu};
use astra_engine_client::scene::SceneFile;
use document::Document;
use files::Keeper;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub use astra;
pub use build::Source;
pub use eye::Eye;
pub use held::{Held, Touch};
pub use keeper::Writer;
pub use lens::{LONG, Lens, far};
pub use look::{fonts, theme};
pub use opened::{Opened, Saved};
pub use panel::{Desk, Panel, Preview};
pub use pull::{Grip, Handles, Pull, Pulled};

/// A game that is edited.
#[derive(Clone)]
pub struct Project {
    /// Where its scenes and models are.
    folder: PathBuf,
    app: Arc<dyn Fn() -> App + Send + Sync>,
    source: Option<Source>,
    panels: Vec<Panel>,
}

impl Project {
    /// A project in a folder. `app` makes the game with all of its gems, but without
    /// [`ClientGem`](astra_engine_client::ClientGem), as the editor has the window. It is called
    /// again every time that the game is played.
    pub fn new(folder: impl Into<PathBuf>, app: impl Fn() -> App + Send + Sync + 'static) -> Self {
        let folder = folder.into();
        Self {
            // So that it has a name, also for `.`.
            folder: folder.canonicalize().unwrap_or(folder),
            app: Arc::new(app),
            source: None,
            panels: vec![],
        }
    }

    /// Lets people write [scripts](astra_engine_client::script) for the game while it is
    /// edited. They are in the folder `scripts` of the project, whose `mod.rs` the editor
    /// writes. The program has that file as a module and calls its `add`:
    ///
    /// ```ignore
    /// #[path = "../scripts/mod.rs"]
    /// mod scripts;
    ///
    /// fn game() -> App {
    ///     let mut app = App::new();
    ///     scripts::add(&mut app);
    ///     app
    /// }
    ///
    /// Project::new(".", game).scripts(ae_editor::source!())
    /// ```
    ///
    /// When code changes, the editor builds the program again and lets it take over the
    /// window. For that, [`run`] starts the program a second time, and `main` should do
    /// nothing before it that must happen only once.
    #[must_use]
    pub fn scripts(mut self, source: Source) -> Self {
        self.source = Some(source);
        self
    }

    /// Adds a panel to the window, such as the one that a gem has for its own files. It is in
    /// the menu "Window", and in front once one of its files is opened.
    #[must_use]
    pub fn panel(mut self, panel: Panel) -> Self {
        self.panels.push(panel);
        self
    }
}

/// Opens the editor and runs until its window is closed. It begins with a scene, with what was
/// not saved the last time, or with a new one.
///
/// `options` controls the run itself, such as its length in a smoke test. Its window and looks
/// are the editor's own. Must be called from the main thread.
///
/// # Errors
///
/// Fails if the scene cannot be read, the window or the GPU cannot be set up, or the GPU fails
/// while running.
pub fn run(
    project: Project,
    scene: Option<&Path>,
    options: AppOptions,
) -> Result<RunReport, Box<dyn std::error::Error>> {
    // Counted frames are for trying it out, which should leave nothing behind.
    let trying = options.exit_after_frames.is_some() || options.exit_after.is_some();
    let source = project.source.filter(|_| !trying);
    if source.is_some() && !relay::is_editor() {
        match relay::lead()? {}
    }
    log::listen();
    let state = source.and_then(|_| relay::State::take());
    let file = match &state {
        Some(state) => state.file(),
        None => scene.map(Path::to_path_buf),
    };
    let scene = match &state {
        Some(state) => Some(state.scene()),
        None => scene.map(SceneFile::read).transpose()?,
    };
    let place = state.as_ref().and_then(relay::State::place);
    let kept = files::folder().filter(|_| !trying).and_then(Keeper::new);
    let (keeper, left) = kept.map_or((None, None), |(k, left)| (Some(Rc::new(k)), left));
    // The editor before this one has left what it had in its state.
    let left = left.filter(|_| state.is_none());
    let options = AppOptions {
        window: WindowOptions {
            title: "Astra Engine".into(),
            size: Size::new(1600., 940.),
            min_size: Some(Size::new(1000., 600.)),
            resizable: true,
            custom_title_bar: true,
        },
        background: theme().anchors.surface,
        theme: theme(),
        text_hinting: false,
        gpu: GpuRequest {
            features: Gpu::FEATURES | wgpu::Features::TIMESTAMP_QUERY,
            high_performance: true,
        },
        ..options
    };
    let mine = keeper.clone();
    let report = astra::app::run_ui_at(options, place, fonts, move || {
        let document = match (scene, left) {
            (None, Some((file, left))) => {
                let document = Document::new(&project, left, file);
                document.unsaved();
                document
            }
            (scene, left) => {
                let document = Document::new(&project, scene, file);
                if let (Some((_, left)), Some(keeper)) = (left, &mine)
                    && keeper.put_aside(&left)
                {
                    document.tell("Something was not saved last time. It is in File, Open recent.");
                }
                document
            }
        };
        if state.is_some()
            && let Some(why) = document.stage(|s| s.broken.clone())
        {
            relay::give_up(&why);
        }
        if let Some(keeper) = mine {
            if let Some(kept) = keeper.layout() {
                document.layout.restore(kept);
            }
            document.keep(keeper);
        }
        let plays = state.as_ref().is_some_and(|s| s.plays);
        if let Some(state) = state {
            state.restore(document);
        }
        let relay = source.map(|source| {
            document.build_with(build::Builder::start(&project.folder, source));
            window::Relay {
                orders: relay::listen(),
                is_over: astra::reactive::signal(false),
                since: 0,
            }
        });
        if plays {
            document.start();
        }
        window::root(document, relay)
    });
    // Whatever closed the window, the last changes are on the disk before the program ends.
    if let Some(keeper) = keeper {
        keeper.finish();
    }
    Ok(report?)
}

/// What a [`screenshot`] shows.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    /// The scene, or a new one.
    pub scene: Option<PathBuf>,
    /// The object that is selected, by its name.
    pub selected: Option<String>,
    /// The arrangement of the panels, or the first one.
    pub layout: Option<String>,
    /// Panels that are in front.
    pub panels: Vec<String>,
    /// Controls and entries of menus that are clicked one after the other, by their names.
    /// `type:light` types something instead, `wait:10` draws as many pictures, and
    /// `drag:Lamp:40,-10` drags something by as many pixels to the right and down.
    /// `hold:Lamp:40,-10` does the same and does not let go.
    pub clicks: Vec<String>,
    /// How many ticks the game has run, if it is played.
    pub ticks: Option<u32>,
}

/// Draws the editor into a PNG file, without a window.
///
/// # Errors
///
/// Fails if the scene cannot be read, something is asked for that is not there, there is no
/// GPU that can do it, or the file cannot be written.
pub fn screenshot(
    project: &Project,
    shown: &Shown,
    path: &Path,
    [width, height]: [u32; 2],
) -> Result<(), Box<dyn std::error::Error>> {
    log::listen();
    // The engine has to go before the thread that it was used on.
    let scope = Scope::new();
    // One picture cannot wait for materials that come later.
    let mut project = project.clone();
    let app = Arc::clone(&project.app);
    project.app = Arc::new(move || {
        let mut app = app();
        app.insert_resource(WaitsForKinds);
        app
    });
    let drawn = scope.run(|| draw(&project, shown, path, [width, height]));
    scope.dispose();
    drawn
}

/// A window as it is asked for, before anything is clicked.
fn set_up(project: &Project, shown: &Shown) -> Result<Document, Box<dyn std::error::Error>> {
    let scene = shown.scene.as_ref().map(SceneFile::read).transpose()?;
    let document = Document::new(project, scene, shown.scene.clone());
    if let Some(source) = project.source {
        document.build_with(build::Builder::idle(&project.folder, source));
        document.program.set(code::programs().into_iter().next());
    }
    if let Some(name) = &shown.layout {
        let mut all = dock::Dock::presets().into_iter();
        let found = all.find(|(n, _)| n.eq_ignore_ascii_case(name));
        let (_, dock) = found.ok_or_else(|| format!("there is no layout {name}"))?;
        document.layout.dock.set(dock);
    }
    if shown.ticks.is_some() {
        // Nothing is built for a picture, so there is nothing to wait for.
        document.start();
    }
    for name in &shown.panels {
        let layout = document.layout;
        let own = [panel::Home::Screen, panel::Home::Mode].map(|home| layout.own(home));
        let mut all = layout.panes().into_iter().chain(own.into_iter().flatten());
        let found = all.find(|p| p.name().eq_ignore_ascii_case(name));
        let pane = found.ok_or_else(|| format!("there is no panel {name}"))?;
        document.layout.show(pane);
    }
    if let Some(name) = &shown.selected {
        let scene = document.now();
        let found = scene.objects().iter().find(|o| o.name == *name);
        let object = found.ok_or_else(|| format!("there is no object {name}"))?;
        document.select(vec![object.id]);
        document.focus();
    }
    Ok(document)
}

type Done = Result<(), Box<dyn std::error::Error>>;

/// Clicks and types what is asked for. `draw` is called after each step.
fn click(ui: &mut Ui, clicks: &[String], draw: &mut dyn FnMut(&mut Ui) -> Done) -> Done {
    for name in clicks {
        if let Some(count) = name.strip_prefix("wait:") {
            for _ in 0..count.parse()? {
                draw(ui)?;
            }
            continue;
        }
        if let Some(text) = name.strip_prefix("type:") {
            ui.handle_input(InputEvent::Key {
                key: Key::Character(text.into()),
                pressed: true,
                repeat: false,
                text: Some(text.into()),
            });
            draw(ui)?;
            continue;
        }
        let held = name.strip_prefix("hold:");
        let dragged = name.strip_prefix("drag:").or(held);
        let dragged = dragged.and_then(|n| n.rsplit_once(':'));
        let (name, by) = dragged.unwrap_or((name, ""));
        let tree = ui.access_tree();
        let found = tree
            .nodes
            .iter()
            .rfind(|n| n.label.as_deref() == Some(name));
        let at = found
            .ok_or_else(|| format!("there is no {name}"))?
            .rect
            .center();
        ui.handle_input(InputEvent::PointerMove(at));
        let button = PointerButton::Primary;
        let press = |pressed| InputEvent::PointerButton { button, pressed };
        ui.handle_input(press(true));
        if let Some((x, y)) = by.split_once(',') {
            let by = astra::Vec2::new(x.parse()?, y.parse()?);
            for step in 1..=4_u8 {
                let to = at + by * (f32::from(step) / 4.);
                ui.handle_input(InputEvent::PointerMove(to));
                draw(ui)?;
            }
        }
        if held.is_none() {
            ui.handle_input(press(false));
        }
        draw(ui)?;
        draw(ui)?;
    }
    Ok(())
}

/// What a screen reader says in the window after some clicks, for tests of panels. Nothing is
/// drawn, so it needs no GPU, and 3D views stay empty.
///
/// # Errors
///
/// Fails if the scene cannot be read, or something is asked for that is not there.
pub fn read_window(
    project: &Project,
    shown: &Shown,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let scope = Scope::new();
    let read = scope.run(|| {
        let document = set_up(project, shown)?;
        let mut ui = Ui::with_theme(fonts(), theme(), window::root(document, None));
        ui.set_size(Size::new(2200., 1300.));
        let mut time = Duration::ZERO;
        let mut frame = |ui: &mut Ui| {
            ui.frame(time);
            time += Duration::from_millis(450);
            Ok(())
        };
        frame(&mut ui)?;
        frame(&mut ui)?;
        click(&mut ui, &shown.clicks, &mut frame)?;
        frame(&mut ui)?;
        let nodes = ui.access_tree().nodes;
        Ok(nodes.into_iter().filter_map(|n| n.label).collect())
    });
    scope.dispose();
    read
}

fn draw(
    project: &Project,
    shown: &Shown,
    path: &Path,
    [width, height]: [u32; 2],
) -> Result<(), Box<dyn std::error::Error>> {
    let document = set_up(project, shown)?;
    let gpu = GpuContext::new_headless_with(GpuRequest {
        features: Gpu::FEATURES | wgpu::Features::TIMESTAMP_QUERY,
        high_performance: true,
    })?;
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let mut ui = Ui::with_theme(fonts(), theme(), window::root(document, None));
    let scale = if width > 2400 { 2. } else { 1. };
    ui.set_size(Size::new(width as f32 / scale, height as f32 / scale));
    let mut time = Duration::ZERO;
    let mut draw = |ui: &mut Ui| {
        let (list, _) = ui.frame(time);
        time += Duration::from_millis(450);
        renderer.render_to_image(&gpu, list, width, height, scale, look::BAR)
    };
    // The first one brings the scene to the GPU, and transitions end before the last one.
    draw(&mut ui)?;
    for _ in 0..shown.ticks.unwrap_or(0) {
        document.advance(None);
    }
    document.log_round.set(log::round());
    draw(&mut ui)?;
    click(&mut ui, &shown.clicks, &mut |ui| {
        draw(ui)?;
        Ok(())
    })?;
    while document.refine() {
        draw(&mut ui)?;
    }
    let (image, _) = draw(&mut ui)?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    Ok(())
}

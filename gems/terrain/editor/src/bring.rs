//! Bringing land in from pictures, and writing it into some.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ae_editor::Desk;
use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, batch, signal, untrack};
use ae_editor::astra::ui::{Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};
use ae_editor::astra::widgets::{Button, Dropdown, Dynamic, Flex, MenuEntry, TextCache};
use ae_editor::astra::{FileDialogMode, FileDialogRequest};
use ae_editor::kit::{self, Pictured, icons};
use ae_gem_terrain::{Import, ImportGround, LAYERS, Land, Picture, Source, cook};

use crate::{free_folder, number, place};

const ENDINGS: [&str; 5] = ["png", "tif", "tiff", "raw", "r16"];

/// What a thread has done so far.
enum Work {
    Rests,
    /// What is done, and how many of how many parts.
    Runs(&'static str, Arc<[AtomicUsize; 2]>),
    Found(Box<Import>),
    /// Land was made in this folder of the project.
    Made(String),
    Failed(String),
    Written(String),
}

/// What the panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Rests,
    Runs,
    Found,
}

/// Everything about one import. Copies are the same.
#[derive(Clone, Copy)]
pub(crate) struct Bring {
    desk: Desk,
    stage: Signal<Stage>,
    work: Signal<Arc<Mutex<Work>>>,
    says: Signal<Vec<String>>,
    spacing: Signal<f64>,
    low: Signal<f64>,
    high: Signal<f64>,
}

fn lock(work: &Mutex<Work>) -> MutexGuard<'_, Work> {
    work.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts what was read, for how far it is.
struct Counted<'a>(&'a Import, &'a AtomicUsize);

impl Source for Counted<'_> {
    type Ground<'b>
        = ImportGround<'b>
    where
        Self: 'b;
    fn spacing(&self) -> f32 {
        Source::spacing(self.0)
    }
    fn ground(&self, corner: [f64; 2], side: f64) -> std::io::Result<ImportGround<'_>> {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.ground(corner, side)
    }
}

impl Bring {
    pub fn new(desk: Desk) -> Self {
        Self {
            desk,
            stage: signal(Stage::Rests),
            work: signal(Arc::new(Mutex::new(Work::Rests))),
            says: signal(vec![]),
            spacing: signal(2.0),
            low: signal(0.0),
            high: signal(512.0),
        }
    }

    /// Does something in a thread, so that the window goes on.
    fn run(self, what: &'static str, run: impl FnOnce(&[AtomicUsize; 2]) -> Work + Send + 'static) {
        let parts = Arc::new([const { AtomicUsize::new(0) }; 2]);
        let work = self.work.get_untracked();
        *lock(&work) = Work::Runs(what, Arc::clone(&parts));
        let own = Arc::clone(&work);
        let job = move || {
            let done = run(&parts);
            *lock(&own) = done;
        };
        let thread = std::thread::Builder::new().name("land".into()).spawn(job);
        if let Err(error) = thread {
            *lock(&work) = Work::Failed(error.to_string());
        }
        self.stage.set(Stage::Runs);
    }

    fn look(self, path: PathBuf) {
        self.run("Reading the heights", move |_| match Import::open(path) {
            Ok(import) => Work::Found(Box::new(import)),
            Err(error) => Work::Failed(error.to_string()),
        });
    }

    /// Takes over what a thread has done. Returns whether it goes on.
    fn follow(self) -> bool {
        let work = self.work.get_untracked();
        let mut own = lock(&work);
        match &*own {
            Work::Runs(..) => return true,
            Work::Rests => {}
            Work::Found(import) => {
                let [wide, high] = import.size();
                let files = match import.tiles() {
                    1 => String::new(),
                    n => format!("  ·  {n} tiles"),
                };
                let (spacing, range) = (import.spacing, import.range);
                batch(|| {
                    self.says
                        .set(vec![format!("{wide} × {high} heights{files}")]);
                    self.spacing.set(spacing[1]);
                    self.low.set(range[0].into());
                    self.high.set(range[1].into());
                    self.stage.set(Stage::Found);
                });
                return false;
            }
            Work::Made(path) => {
                place(self.desk, path);
                self.desk.tell("The land is made");
            }
            Work::Failed(error) => self.desk.tell(error.clone()),
            Work::Written(path) => self.desk.tell(format!("{path} is written")),
        }
        *own = Work::Rests;
        drop(own);
        self.stage.set(Stage::Rests);
        false
    }

    /// Changes what was found, if something was.
    fn with(self, change: impl FnOnce(&mut Import)) {
        if let Work::Found(import) = &mut *lock(&self.work.get_untracked()) {
            change(import);
        }
    }

    fn mask(self, layer: usize, path: &Path) {
        let mut result = Ok(());
        self.with(|import| result = import.mask(layer, path));
        match result {
            Ok(()) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.says
                    .update(|all| all.push(format!("{}  ·  {name}", LAYERS[layer])));
            }
            Err(error) => self.desk.tell(error.to_string()),
        }
    }

    fn make(self) {
        let (spacing, low, high) = (self.spacing, self.low, self.high);
        let [low, high] = [low, high].map(|v| v.get_untracked() as f32);
        if high <= low {
            return self
                .desk
                .tell("The highest place has to be above the lowest one");
        }
        let mut area = None;
        self.with(|import| {
            let times = spacing.get_untracked() / import.spacing[1];
            import.spacing = import.spacing.map(|v| v * times);
            if !import.knows_heights() {
                import.range = [low, high];
            }
            area = import.area();
        });
        let Some(area) = area else {
            return self.desk.tell("That is more land than there can be");
        };
        let work = self.work.get_untracked();
        let found = std::mem::replace(&mut *lock(&work), Work::Rests);
        let Work::Found(import) = found else { return };
        let path = free_folder(self.desk);
        let folder = self.desk.folder().join(&path);
        self.run("Making land", move |[done, all]| {
            let level = (Source::spacing(&*import) / 2.0).log2().max(0.0) as u32;
            let pages = area.size.map(|n| ((n as usize * 4) >> level).max(1));
            all.store(pages[0] * pages[1], Ordering::Relaxed);
            match cook(&Counted(&import, done), area, import.scale(), folder) {
                Ok(_) => Work::Made(path),
                Err(error) => Work::Failed(error.to_string()),
            }
        });
    }

    /// Writes heights or a layer of land into a picture.
    pub fn write(self, cx: &mut EventCx<'_>, land: Land, picture: Picture) {
        let request = FileDialogRequest {
            title: "Write a picture of the land".into(),
            mode: FileDialogMode::Save,
            current: self.desk.folder(),
            filters: vec![("Pictures".into(), vec!["png".into(), "r16".into()])],
        };
        let Some(mut path) = cx.pick_path(&request) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        self.run("Writing", move |_| match land.export(picture, 0, &path) {
            Ok(()) => Work::Written(path.display().to_string()),
            Err(error) => Work::Failed(error.to_string()),
        });
    }

    /// A menu with the pictures of the project, and one for all others.
    fn choose(self, cx: &mut EventCx<'_>, take: impl Fn(PathBuf) + Clone + 'static) {
        let desk = self.desk;
        let mut entries: Vec<MenuEntry> = untrack(|| desk.files(&ENDINGS))
            .into_iter()
            .map(|path| {
                let (full, take) = (desk.folder().join(&path), take.clone());
                MenuEntry::item(path, None, move |_| take(full.clone()))
            })
            .collect();
        if !entries.is_empty() {
            entries.push(MenuEntry::separator());
        }
        let other = MenuEntry::item("Another file…", None, move |cx| {
            let request = FileDialogRequest {
                title: "Choose heights".into(),
                mode: FileDialogMode::Open,
                current: desk.folder(),
                filters: vec![("Pictures".into(), ENDINGS.map(String::from).into())],
            };
            if let Some(path) = cx.pick_path(&request) {
                take(path);
            }
        });
        entries.push(other.icon(icons::OPEN));
        Dropdown::new(entries).open(cx);
    }

    /// The part of the panel for bringing land in.
    pub fn element(self) -> Element {
        let rows = match self.stage.get_untracked() {
            Stage::Rests => vec![],
            Stage::Runs => vec![self.progress()],
            Stage::Found => self.found(),
        };
        let open = kit::button(icons::OPEN, "Choose heights", move |cx| {
            if self.stage.get_untracked() != Stage::Runs {
                self.choose(cx, move |path| self.look(path));
            }
        });
        let head = kit::title("From a picture", [open]);
        Flex::column().with(std::iter::once(head).chain(rows).collect::<Vec<_>>())
    }

    /// The progress of a thread, if one runs.
    pub fn running(self) -> Option<Element> {
        (self.stage.get_untracked() == Stage::Runs).then(|| self.progress())
    }

    /// What is going on. The panel is made again when that changes.
    pub fn stage(self) -> Stage {
        self.stage.get()
    }

    fn progress(self) -> Element {
        Element::new(Progress {
            bring: self,
            text: TextCache::default(),
        })
    }

    fn found(self) -> Vec<Element> {
        let mut knows = false;
        self.with(|import| knows = import.knows_heights());
        let says = Dynamic::new(
            move || self.says.get(),
            |says| {
                let line = |text: &String| kit::title(text.clone(), []);
                Flex::column().with(says.iter().map(line).collect::<Vec<_>>())
            },
        );
        let field = |name, value| number(name, value, -12_000.0, 12_000.0, " m");
        let mask = kit::button(icons::BRUSH, "Add a mask for a layer", move |cx| {
            let entries = LAYERS.iter().enumerate().map(|(layer, name)| {
                MenuEntry::item(*name, None, move |cx| {
                    self.choose(cx, move |path| self.mask(layer, &path));
                })
            });
            Dropdown::new(entries.collect()).open(cx);
        });
        let spacing = number("Between heights", self.spacing, 0.1, 10_000.0, " m");
        let mut rows = vec![
            says.into(),
            kit::row("Between heights", vec![(1.0, spacing)]),
        ];
        if !knows {
            rows.push(kit::row(
                "Black, white",
                vec![
                    (1.0, field("Black", self.low)),
                    (1.0, field("White", self.high)),
                ],
            ));
        }
        let make = Button::new("Import", move || self.make()).into();
        rows.push(kit::row("Masks", vec![(-30.0, mask)]));
        rows.push(kit::row("", vec![(1.0, make)]));
        rows
    }
}

/// Asks a thread how far it is, as long as it runs.
struct Progress {
    bring: Bring,
    text: TextCache,
}

impl Widget for Progress {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_animation();
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(kit::HIGH))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let work = self.bring.work.get_untracked();
        let Work::Runs(what, parts) = &*lock(&work) else {
            return;
        };
        let [done, all] = [0, 1].map(|i| parts[i].load(Ordering::Relaxed));
        // Nobody knows how much there is before all is set.
        let text = match (done * 100).checked_div(all) {
            None => format!("{what} …"),
            Some(share) => format!("{what}  ·  {}%", share.min(99)),
        };
        let room = [r.x() + 12.0, r.max.x - 12.0];
        kit::line(cx, &mut self.text, &text, room, r.center().y, kit::TITLE);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if !matches!(event, Event::AnimationFrame { .. }) {
            return Propagation::Continue;
        }
        if untrack(|| self.bring.follow()) {
            cx.request_animation();
            cx.request_paint();
        }
        Propagation::Stop
    }
}

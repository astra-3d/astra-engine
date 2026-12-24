//! The files of the project: its folders at the left, and what is in one of them at the right.

use crate::dock::Listing;
use crate::document::{Carried, Document};
use crate::files;
use crate::look::{self, Icon, IconText, Pictured};
use crate::panel::Desk;
use crate::parts::{button, changing, search as search_field};
use crate::rows::{self, HIGH, Seen};
use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, signal, untrack};
use astra::ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget,
};
use astra::widgets::{Dialog, Dropdown, MenuEntry, ScrollArea, TextCache, Tooltip, mark_found};
use astra::{Color, CursorIcon, NamedKey, Point, PointerButton, Rect, ScrollDelta};
use astra_engine_client::scene::{Patterns, SceneFile};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

/// Files that are listed. A project with more has something in it that does not belong there.
const MOST: usize = 20_000;
const DEEPEST: usize = 16;

/// A file or a folder. Its path begins at the project and has `/` between names everywhere.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// Folders come first.
    is_file: bool,
    pub path: String,
    /// In bytes.
    size: u64,
}
impl Entry {
    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }
    fn parent(&self) -> &str {
        parent(&self.path)
    }
}
#[derive(Default)]
struct Found {
    entries: Mutex<Vec<Entry>>,
    round: AtomicU64,
}
/// What is in the folder of the project. A thread looks for changes, so that slow disks do not
/// slow down the window.
pub struct Files {
    pub folder: PathBuf,
    found: Arc<Found>,
}
impl Files {
    pub fn watch(folder: &Path) -> Self {
        let found = Arc::new(Found {
            entries: Mutex::new(scan(folder)),
            round: AtomicU64::new(1),
        });
        let (weak, root) = (Arc::downgrade(&found), folder.to_path_buf());
        // Without it, only changes would not be seen.
        let _ = std::thread::Builder::new()
            .name("project files".into())
            .spawn(move || watch(&root, &weak));
        Self {
            folder: folder.into(),
            found,
        }
    }
    pub fn round(&self) -> u64 {
        self.found.round.load(Ordering::Relaxed)
    }
    fn list(&self) -> Vec<Entry> {
        let entries = self.found.entries.lock();
        entries.unwrap_or_else(PoisonError::into_inner).clone()
    }
    /// Looks at once, after the editor itself has changed something.
    pub fn look(&self) {
        update(&self.folder, &self.found);
    }
    /// The files with one of these endings.
    pub fn with_endings(&self, endings: &[&str]) -> Vec<String> {
        let mut files = self.list();
        files.retain(|e| e.is_file && has_ending(&e.path, endings));
        files.into_iter().map(|e| e.path).collect()
    }
}
fn update(folder: &Path, found: &Found) {
    let now = scan(folder);
    let mut entries = found.entries.lock().unwrap_or_else(PoisonError::into_inner);
    if *entries != now {
        *entries = now;
        found.round.fetch_add(1, Ordering::Relaxed);
    }
}
fn watch(folder: &Path, found: &Weak<Found>) {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(found) = found.upgrade() else { return };
        update(folder, &found);
    }
}
fn scan(folder: &Path) -> Vec<Entry> {
    let mut entries = vec![];
    let mut waiting = vec![(folder.to_path_buf(), String::new(), 0)];
    while let Some((folder, path, depth)) = waiting.pop() {
        let Ok(inside) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in inside.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Links are not followed, as they can lead out of the project or in circles.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let is_built = kind.is_dir() && (name == "target" || name == "node_modules");
            if name.starts_with('.') || is_built || entries.len() >= MOST {
                continue;
            }
            let path = if path.is_empty() {
                name
            } else {
                format!("{path}/{name}")
            };
            if kind.is_dir() && depth < DEEPEST {
                waiting.push((entry.path(), path.clone(), depth + 1));
            }
            if kind.is_dir() || kind.is_file() {
                let size = entry.metadata().map_or(0, |m| m.len());
                entries.push(Entry {
                    is_file: kind.is_file(),
                    size: if kind.is_file() { size } else { 0 },
                    path,
                });
            }
        }
    }
    entries.sort();
    entries
}

fn has_ending(path: &str, endings: &[&str]) -> bool {
    let ending = Path::new(path).extension().and_then(|e| e.to_str());
    ending.is_some_and(|e| endings.iter().any(|o| o.eq_ignore_ascii_case(e)))
}
pub fn is_model(path: &str) -> bool {
    has_ending(path, &["glb", "gltf"])
}
pub fn is_pattern(path: &str) -> bool {
    has_ending(path, &[Patterns::EXTENSION])
}
pub fn is_pattern_file(path: &Path) -> bool {
    path.to_str().is_some_and(is_pattern)
}
fn is_code(path: &str) -> bool {
    has_ending(
        path,
        &["rs", "wgsl", "toml", "json", "ron", "md", "txt", "agraph"],
    )
}
fn is_scene(path: &str) -> bool {
    has_ending(path, &[SceneFile::EXTENSION])
}
/// The icon of a file, its colour, and what kind of file it is.
fn icon(path: &str, is_file: bool) -> (Icon, Color, &'static str) {
    if !is_file {
        (look::FOLDER, look::hex(0x8FA3B0), "Folder")
    } else if is_scene(path) {
        (look::SCENE, look::SELECTED, "Scene")
    } else if is_pattern(path) {
        (look::OBJECT, look::EDGE, "Object")
    } else if is_model(path) {
        (look::MODEL, look::hex(0xFFB43D), "Model")
    } else if has_ending(
        path,
        &["png", "jpg", "jpeg", "ktx2", "exr", "hdr", "webp", "tga"],
    ) {
        (look::IMAGE, look::hex(0x8FD06A), "Picture")
    } else if has_ending(path, &["rs"]) {
        (look::RUST, look::RUST_COLOR, "Script")
    } else if has_ending(path, &["agraph"]) {
        (look::GRAPH, look::hex(0x5FD0C5), "Animation graph")
    } else if is_code(path) {
        (look::CODE, look::hex(0x4DB2FF), "Code")
    } else if has_ending(path, &["wav", "ogg", "mp3", "flac"]) {
        (look::SOUND, look::hex(0xF08CC8), "Sound")
    } else if has_ending(path, &["avfx"]) {
        (look::EFFECT, look::hex(0xB49CF5), "Effect")
    } else if has_ending(path, &["amaterial"]) {
        (look::PALETTE, look::hex(0xF2A65A), "Material")
    } else {
        (look::FILE, look::LABEL, "File")
    }
}
fn size(bytes: u64) -> String {
    let mut size = bytes as f64;
    for unit in ["B", "KB", "MB"] {
        if size < 1000. {
            let digits = usize::from(unit != "B" && size < 100.);
            return format!("{size:.digits$} {unit}");
        }
        size /= 1000.;
    }
    format!("{size:.1} GB")
}

pub fn project(document: Document) -> Element {
    let place = Place {
        document,
        folder: signal(String::new()),
        search: signal(String::new()),
        opened: signal(BTreeSet::from([String::new()])),
        chosen: signal(None),
        wide: signal(400.),
    };
    let field = search_field(place.search, "Search", "Search the project");
    let new = button(look::NEW_FOLDER, "New folder", move |cx| {
        new_folder(cx, place);
    });
    let script = document.builder().is_some().then(|| {
        button(look::RUST, "New script", move |cx| {
            new_script(cx, document, false);
        })
    });
    let view = document.layout.files;
    let kind = move |rows: bool, icon, name| {
        let is_on = move || (icon, view.get().rows == rows);
        changing(is_on, name, move |_| view.update(|v| v.rows = rows))
    };
    let kinds = [
        kind(true, look::LIST, "As a list"),
        kind(false, look::TILES, "As tiles"),
    ];
    let zoom = Tooltip::new("Size of the tiles").with(Zoom { view });
    let trees = Seen::default();
    let tree = Tree {
        place,
        seen: Rc::clone(&trees),
        held: None,
        over: None,
        slots: vec![],
    };
    let items = Seen::default();
    let grid = Grid {
        place,
        seen: Rc::clone(&items),
        held: None,
        over: None,
        slots: vec![],
    };
    let browser = Browser {
        place,
        has_script: script.is_some(),
        path: TextCache::default(),
        areas: [trees, items],
        right: 0.,
    };
    let scroll = || ScrollArea::new().auto_hide();
    let [rows, tiles] = kinds;
    let (tree, grid) = (scroll().with(tree), scroll().with(grid));
    let all = [field, new, rows, tiles, zoom, tree, grid];
    Element::new(browser).children(all.into_iter().chain(script))
}
/// What was pressed, where, and whether it has been dragged away since.
type Held = Option<(Entry, Point, bool)>;
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}
#[derive(Clone, Copy)]
struct Place {
    document: Document,
    /// The folder that is open. The project itself has no name.
    folder: Signal<String>,
    search: Signal<String>,
    /// Folders whose insides the tree shows.
    opened: Signal<BTreeSet<String>>,
    chosen: Signal<Option<String>>,
    /// The width that tiles can fill.
    wide: Signal<f32>,
}
impl Place {
    fn entries(self) -> Vec<Entry> {
        let _ = self.document.files_round.get();
        self.document.files.with(|f| f.list())
    }
    fn go(self, folder: &str) {
        self.search.set_if_changed(String::new());
        self.chosen.set(None);
        self.folder.set_if_changed(folder.into());
        // The tree shows where one is.
        let mut opened = self.opened.get_untracked();
        let mut above = folder;
        while !above.is_empty() {
            above = parent(above);
            opened.insert(above.into());
        }
        self.opened.set_if_changed(opened);
    }
    fn choose(self, entry: &Entry) {
        self.go(entry.parent());
        self.chosen.set(Some(entry.path.clone()));
    }
    fn open(self, cx: &mut EventCx<'_>, entry: &Entry) {
        let document = self.document;
        if !entry.is_file {
            self.go(&entry.path);
        } else if is_scene(&entry.path) || is_pattern(&entry.path) {
            files::open_recent(cx, document, self.full(&entry.path));
        } else if is_model(&entry.path) {
            document.add_file(&entry.path, None);
        } else if let Some(name) = document.layout.opener(&entry.path) {
            Desk { document, name }.open(Some(&entry.path));
        } else if is_code(&entry.path) {
            document.open_code(&self.full(&entry.path), 1);
        } else {
            reveal(document, &self.full(&entry.path));
        }
    }
    fn menu(self, cx: &mut EventCx<'_>, entry: Option<&Entry>, at: Point) {
        let mut entries = vec![];
        if let Some(entry) = entry {
            let (path, full) = (entry.path.clone(), self.full(&entry.path));
            let opened = entry.clone();
            let title = match entry.is_file {
                true if is_scene(&path) || is_pattern(&path) => Some(("Open", look::OPEN)),
                true if is_model(&path) => Some(("Add to the scene", look::ADD)),
                true if is_code(&path) => Some(("Open", look::CODE)),
                true => None,
                false => Some(("Open", look::OPEN)),
            };
            if let Some((title, icon)) = title {
                let open = move |cx: &mut EventCx<'_>| self.open(cx, &opened);
                entries.push(MenuEntry::item(title, None, open).icon(icon));
            }
            if is_pattern(&path) {
                let path = path.clone();
                let add = move |_: &mut EventCx<'_>| self.document.add_file(&path, None);
                let add = MenuEntry::item("Add to the scene", None, add);
                entries.push(add.icon(look::ADD));
            }
            if entry.is_file && self.document.layout.opener(&path).is_some() {
                let code = self.full(&path);
                let open = move |_: &mut EventCx<'_>| self.document.open_code(&code, 1);
                entries.push(MenuEntry::item("Open as text", None, open).icon(look::CODE));
            }
            let copy = move |cx: &mut EventCx<'_>| cx.set_clipboard_text(&path);
            entries.push(MenuEntry::item("Copy the path", None, copy).icon(look::COPY));
            let show = move |_: &mut EventCx<'_>| reveal(self.document, &full);
            let show = MenuEntry::item("Show in the file manager", None, show);
            entries.push(show.icon(look::SHOW));
            entries.push(MenuEntry::separator());
        }
        let new = MenuEntry::item("New folder…", None, move |cx| new_folder(cx, self));
        entries.push(new.icon(look::NEW_FOLDER));
        if self.document.builder().is_some() {
            let new = move |cx: &mut EventCx<'_>| new_script(cx, self.document, false);
            entries.push(MenuEntry::item("New script…", None, new).icon_in(look::part("Script")));
        }
        Dropdown::new(entries).open_at(cx, Rect::from_xywh(at.x, at.y, 0., 0.));
    }
    /// Takes a model or an object along with the pointer.
    fn drag(self, held: &mut Held, cx: &mut EventCx<'_>, at: Point) {
        let Some((entry, from, away)) = held else {
            return;
        };
        let by = at - *from;
        *away |= by.x.hypot(by.y) > 6.;
        if *away && (is_model(&entry.path) || is_pattern(&entry.path)) {
            cx.set_cursor(CursorIcon::Grabbing);
            let path = entry.path.clone();
            self.document.carried.set(Some(Carried { path, at }));
        }
    }
    fn drop(self, held: &mut Held, cx: &mut EventCx<'_>, at: Point) {
        *held = None;
        let document = self.document;
        let Some(what) = document.carried.get_untracked() else {
            return;
        };
        document.carried.set(None);
        cx.set_cursor(CursorIcon::Default);
        if document.sight.area.get_untracked().contains(at) {
            let at = crate::hands::ground(document, at);
            document.add_file(&what.path, at);
        }
    }
    fn full(self, path: &str) -> PathBuf {
        self.document.files.get_untracked().folder.join(path)
    }
}
fn new_folder(cx: &mut EventCx<'_>, place: Place) {
    Dialog::prompt(cx, "New folder", "New folder".into(), move |name| {
        let name = name.trim();
        // A name, and not a way out of the project.
        let is_name =
            !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':']);
        if !is_name {
            place.document.tell("This cannot be the name of a folder.");
            return;
        }
        let path = place.full(&place.folder.get_untracked()).join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                let files = place.document.files.get_untracked();
                files.look();
                place.document.files_round.set(files.round());
            }
            Err(e) => place.document.tell(format!("There is no new folder: {e}")),
        }
    });
}
/// Asks for the name of a new script, writes it, and opens it.
pub fn new_script(cx: &mut EventCx<'_>, document: Document, for_selected: bool) {
    Dialog::prompt(cx, "New script", "Mover".into(), move |name| {
        document.new_script(&name, for_selected);
    });
}
/// Shows a file in the file manager of the system.
fn reveal(document: Document, path: &Path) {
    use std::process::Command;
    let folder = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    let started = if cfg!(target_os = "macos") {
        Command::new("open").arg("-R").arg(path).spawn()
    } else if cfg!(target_os = "windows") {
        Command::new("explorer").arg(folder.unwrap_or(path)).spawn()
    } else {
        Command::new("xdg-open").arg(folder.unwrap_or(path)).spawn()
    };
    match started {
        // Waited for elsewhere, so that nothing is left behind and the window goes on.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => document.tell(format!("The folder cannot be shown: {e}")),
    }
}

struct Browser {
    place: Place,
    /// The last child is a button for scripts.
    has_script: bool,
    path: TextCache,
    areas: [Seen; 2],
    /// Where the controls begin.
    right: f32,
}
impl Browser {
    fn split(r: Rect) -> f32 {
        r.x() + (r.width() * 0.24).clamp(110., 240.).min(r.width())
    }
}
impl Widget for Browser {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let (x, top) = (Self::split(r), (r.y() + rows::TOP).min(r.max.y));
        let y = r.y() + 7.;
        let mut places = [Rect::ZERO; 5];
        let mut script = Rect::ZERO;
        let rows = self.place.document.layout.files.get().rows;
        let mut right = r.max.x - 10.;
        // From the right, as long as there is room. What matters most comes first.
        let wide = (r.width() * 0.26).clamp(90., 240.);
        let script_wide = if self.has_script { 26. } else { 0. };
        for (i, wide) in [(1, 26.), (7, script_wide), (3, 26.), (2, 26.), (0, wide)] {
            if wide > 0. && right - wide > x + 40. && !r.is_empty() {
                let high = if i == 0 { 28. } else { 26. };
                let top = if i == 0 { y - 1. } else { y };
                let place = if i == 7 { &mut script } else { &mut places[i] };
                *place = Rect::from_xywh(right - wide, top, wide, high);
                right -= wide + if i == 2 { 10. } else { 4. };
            }
        }
        self.right = right;
        // The size of tiles is set in the corner below them.
        let has_zoom = !rows && r.max.x - x > 130. && r.max.y - top > 80.;
        let foot = if has_zoom { 26. } else { 0. };
        if has_zoom {
            places[4] = Rect::from_xywh(r.max.x - 106., r.max.y - foot, 96., foot);
        }
        for (i, place) in places.into_iter().enumerate() {
            cx.place_child(i, place);
        }
        if self.has_script {
            cx.place_child(7, script);
        }
        let areas = [
            Rect::new(r.x(), (r.y() + 6.).min(r.max.y), x, r.max.y),
            Rect::new(x + 1., top, r.max.x.max(x + 1.), r.max.y - foot),
        ];
        for (i, area) in areas.into_iter().enumerate() {
            self.areas[i].set(area);
            cx.place_child(5 + i, area);
        }
        self.place.wide.set_if_changed(areas[1].width());
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let x = Self::split(r);
        cx.list()
            .fill_rect(Rect::new(x, r.y(), x + 1., r.max.y), look::CANVAS);
        let folder = self.place.folder.get();
        let root = self.place.document.files.with(|f| {
            let name = f.folder.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        });
        let path = [root.as_str()].into_iter().chain(folder.split('/'));
        let path: Vec<_> = path.filter(|p| !p.is_empty()).collect();
        let path = if self.place.search.with(String::is_empty) {
            path.join("  ›  ")
        } else {
            "Found in the project".into()
        };
        let middle = r.y() + rows::TOP / 2.;
        let room = [x + 14., self.right - 8.];
        rows::line(cx, &mut self.path, &path, room, middle, look::LABEL);
    }
}

/// How large tiles are.
struct Zoom {
    view: Signal<Listing>,
}
impl Zoom {
    fn set(&self, zoom: f32) {
        let [least, most] = Listing::ZOOM;
        self.view.update(|v| v.zoom = zoom.clamp(least, most));
    }
    fn pull(&self, r: Rect, x: f32) {
        let [least, most] = Listing::ZOOM;
        let part = (x - r.x() - 6.) / (r.width() - 12.).max(1.);
        self.set(least + part * (most - least));
    }
}
impl Widget for Zoom {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::fixed(96.), Extent::fixed(26.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let [least, most] = Listing::ZOOM;
        let part = (self.view.get().zoom - least) / (most - least);
        let (left, right, y) = (r.x() + 6., r.max.x - 6., r.center().y);
        let x = left + part * (right - left);
        let ink = if cx.is_hovered() || cx.is_pressed() || cx.shows_focus() {
            look::TITLE
        } else {
            look::LABEL
        };
        let line = |from: f32, to: f32| Rect::new(from, y - 1., to, y + 1.);
        cx.list()
            .fill_rounded_rect(line(left, right), 1., look::CANVAS);
        cx.list()
            .fill_rounded_rect(line(left, x), 1., look::SELECTED);
        let knob = Rect::new(x - 5., y - 5., x + 5., y + 5.);
        cx.list().fill_rounded_rect(knob, 5., ink);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let zoom = self.view.get_untracked().zoom;
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                clicks: 2,
                ..
            } => self.set(1.),
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => self.pull(cx.rect(), position.x),
            Event::PointerMove { position } if cx.is_pressed() => {
                self.pull(cx.rect(), position.x);
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowLeft) => self.set(zoom - 0.1),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowRight) => self.set(zoom + 0.1),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        Some("Size of the tiles".into())
    }
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    entry: Entry,
    name: String,
    depth: usize,
    /// Whether what is inside is shown, if there is something.
    open: Option<bool>,
}
/// The rows of a project, with what is inside of open folders. The entries are sorted.
fn branches(entries: Vec<Entry>, root: String, opened: &BTreeSet<String>) -> Vec<Item> {
    let mut inside: HashMap<String, Vec<Entry>> = HashMap::new();
    for entry in entries {
        inside.entry(entry.parent().into()).or_default().push(entry);
    }
    let top = Entry {
        is_file: false,
        path: String::new(),
        size: 0,
    };
    let (mut items, mut waiting) = (vec![], vec![(top, 0)]);
    while let Some((entry, depth)) = waiting.pop() {
        let has_some = !entry.is_file && inside.contains_key(&entry.path);
        let open = has_some.then(|| opened.contains(&entry.path));
        if open == Some(true) {
            let children = inside.remove(&entry.path).unwrap_or_default();
            // The last one that waits comes first.
            waiting.extend(children.into_iter().rev().map(|e| (e, depth + 1)));
        }
        let name = if depth == 0 { &root } else { entry.name() };
        items.push(Item {
            name: name.into(),
            depth,
            open,
            entry,
        });
    }
    items
}
#[derive(Default)]
struct Slot {
    text: TextCache,
    icons: [IconText; 2],
}
/// The folders with everything in them, each of which can be opened and closed.
struct Tree {
    place: Place,
    seen: Seen,
    held: Held,
    over: Option<Point>,
    slots: Vec<Slot>,
}
impl Tree {
    fn items(&self) -> Vec<Item> {
        let root = self.place.document.files.with(|f| {
            let name = f.folder.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        });
        let entries = self.place.entries();
        self.place.opened.with(|o| branches(entries, root, o))
    }
    fn caret(row: Rect, depth: usize) -> Rect {
        Rect::from_xywh(
            row.x() + 8. + depth as f32 * 13.,
            row.y(),
            14.,
            row.height(),
        )
    }
    fn toggle(&self, path: &str) {
        self.place.opened.update(|o| {
            if !o.remove(path) {
                o.insert(path.into());
            }
        });
    }
}
impl Widget for Tree {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.items().len() as f32 * HIGH + 8.;
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(high, high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let items = self.items();
        let chosen = self.place.chosen.get();
        let is_chosen = |i: &Item| i.entry.is_file && Some(&i.entry.path) == chosen.as_ref();
        let folder = self.place.folder.get();
        // The file that is chosen if it is in sight, or else its folder.
        let now = items.iter().position(is_chosen).or_else(|| {
            let mut all = items.iter();
            all.position(|i| !i.entry.is_file && i.entry.path == folder)
        });
        let seen = rows::range(&self.seen, r, HIGH, items.len());
        let over = self.over.filter(|_| cx.is_hovered());
        let near = over.and_then(|p| rows::row_at(r, HIGH, items.len(), p.y));
        for i in seen.clone() {
            let (item, row) = (&items[i], rows::row(r, HIGH, i));
            let middle = row.center().y;
            rows::ground(cx, row, now == Some(i), near == Some(i));
            let slot = rows::slot(&mut self.slots, i, &seen);
            let [caret, image] = &mut slot.icons;
            let at = Self::caret(row, item.depth);
            if let Some(open) = item.open {
                let glyph = if open { look::DOWN } else { look::RIGHT };
                caret.paint(cx, glyph, at.center(), 11., look::LABEL);
            }
            let (glyph, color, _) = icon(&item.entry.path, item.entry.is_file);
            let glyph = if item.open == Some(true) {
                look::OPEN
            } else {
                glyph
            };
            image.paint(cx, glyph, Point::new(at.max.x + 9., middle), 15., color);
            let room = [at.max.x + 22., row.max.x - 10.];
            let ink = if now == Some(i) {
                Color::WHITE
            } else {
                look::TITLE
            };
            rows::line(cx, &mut slot.text, &item.name, room, middle, ink);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let (r, place) = (cx.rect(), self.place);
        match event {
            Event::PointerDown {
                position,
                button,
                clicks,
            } => {
                let items = untrack(|| self.items());
                let Some(i) = rows::row_at(r, HIGH, items.len(), position.y) else {
                    return Propagation::Stop;
                };
                let Item {
                    entry, depth, open, ..
                } = &items[i];
                let caret = Self::caret(rows::row(r, HIGH, i), *depth);
                let was_here = place.folder.get_untracked() == entry.path;
                match button {
                    PointerButton::Secondary => {
                        if entry.is_file {
                            place.choose(entry);
                        } else {
                            place.go(&entry.path);
                        }
                        // There is nothing to do with the project as a whole.
                        place.menu(cx, (i > 0).then_some(entry), *position);
                    }
                    PointerButton::Primary if entry.is_file => {
                        place.choose(entry);
                        if *clicks == 2 {
                            place.open(cx, entry);
                        } else {
                            self.held = Some((entry.clone(), *position, false));
                        }
                    }
                    PointerButton::Primary if open.is_some() && caret.contains(*position) => {
                        self.toggle(&entry.path);
                    }
                    PointerButton::Primary => {
                        place.go(&entry.path);
                        let is_closed = *open == Some(false);
                        if is_closed || (was_here && open.is_some() && *clicks == 1) {
                            self.toggle(&entry.path);
                        }
                    }
                    _ => return Propagation::Continue,
                }
            }
            Event::PointerMove { position } => {
                self.over = Some(*position);
                place.drag(&mut self.held, cx, *position);
                cx.request_paint();
            }
            Event::PointerUp { position, .. } => place.drop(&mut self.held, cx, *position),
            Event::WindowFocusLost => {
                self.held = None;
                place.document.carried.set(None);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some("Folders".into())
    }
    fn access_items(&self, rect: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        let items = untrack(|| self.items());
        let item = |(i, item): (usize, &Item)| AccessItem {
            role: Role::ListItem,
            label: item.name.clone(),
            rect: rows::row(rect, HIGH, i),
            state: AccessState {
                expanded: item.open,
                ..Default::default()
            },
            ..Default::default()
        };
        items.iter().enumerate().map(item).collect()
    }
}

/// Where things are: in rows, or in tiles with an icon and two lines for a name.
#[derive(Clone, Copy)]
struct Cells {
    zoom: f32,
    rows: bool,
}
impl Cells {
    fn size(self) -> [f32; 2] {
        // Names need their room also below small icons.
        [(92. * self.zoom).max(80.), 52. + 40. * self.zoom]
    }
    fn high(self) -> f32 {
        if self.rows { HIGH } else { self.size()[1] }
    }
    fn columns(self, wide: f32) -> usize {
        if self.rows {
            return 1;
        }
        ((wide - 16.) / self.size()[0]).floor().max(1.) as usize
    }
    fn cell(self, r: Rect, i: usize) -> Rect {
        if self.rows {
            return rows::row(r, HIGH, i);
        }
        let columns = self.columns(r.width());
        let (x, y) = ((i % columns) as f32, (i / columns) as f32);
        let [wide, high] = self.size();
        let corner = Point::new(r.x() + 8. + x * wide, r.y() + 4. + y * high);
        Rect::from_xywh(corner.x, corner.y, wide - 6., high - 4.)
    }
    fn at(self, r: Rect, count: usize, p: Point) -> Option<usize> {
        (0..count).find(|i| self.cell(r, *i).contains(p))
    }
}
/// What is in the open folder.
struct Grid {
    place: Place,
    seen: Seen,
    held: Held,
    over: Option<Point>,
    slots: Vec<(IconText, [TextCache; 3])>,
}
impl Grid {
    fn items(&self) -> Vec<Entry> {
        let search = self.place.search.get().to_lowercase();
        let folder = self.place.folder.get();
        let mut entries = self.place.entries();
        entries.retain(|e| {
            if search.is_empty() {
                e.parent() == folder
            } else {
                e.name().to_lowercase().contains(&search)
            }
        });
        entries
    }
    fn cells(&self) -> Cells {
        let Listing { rows, zoom } = self.place.document.layout.files.get();
        Cells { zoom, rows }
    }
    /// Name, where it is or what it is, and how large.
    fn row(
        cx: &mut PaintCx<'_>,
        item: &Entry,
        row: Rect,
        search: &str,
        ink: Color,
        slot: &mut Drawn,
    ) {
        let (image, [name, about, bytes]) = slot;
        let (glyph, color, kind) = icon(&item.path, item.is_file);
        let y = row.center().y;
        image.paint(cx, glyph, Point::new(row.x() + 22., y), 16., color);
        // What does not fit is left out, the least needed first.
        let wide = row.width();
        let sizes = if wide > 300. { 84. } else { 0. };
        let kinds = if wide > 420. { wide * 0.3 } else { 0. };
        let end = row.max.x - 14.;
        let room = [row.x() + 38., end - sizes - kinds - 10.];
        rows::found(cx, name, (item.name(), search), room, y, ink);
        if kinds > 0. {
            let left = end - sizes - kinds;
            let about_it = if search.is_empty() {
                kind
            } else {
                item.parent()
            };
            rows::line(
                cx,
                about,
                about_it,
                [left, left + kinds - 10.],
                y,
                look::LABEL,
            );
        }
        if sizes > 0. && item.is_file {
            let text = size(item.size);
            let left = end - look::width(&text);
            rows::line(cx, bytes, &text, [left, row.max.x], y, look::LABEL);
        }
    }
    fn tile(
        cx: &mut PaintCx<'_>,
        item: &Entry,
        tile: Rect,
        search: &str,
        ink: Color,
        slot: &mut Drawn,
    ) {
        let (image, texts) = slot;
        let (glyph, color, _) = icon(&item.path, item.is_file);
        // Two lines of text are below the icon.
        let high = tile.height() - 48.;
        let at = Point::new(tile.center().x, tile.y() + 8. + high / 2.);
        image.paint(cx, glyph, at, high, color);
        // As much of the name as fits into one line, and the rest below.
        let name = item.name();
        let room = tile.width() - 8.;
        let scale = 0.88;
        let fits = |end: &usize| look::width(&name[..*end]) * scale <= room;
        let ends = name.char_indices().map(|(i, c)| i + c.len_utf8());
        let cut = if look::width(name) * scale <= room {
            name.len()
        } else {
            ends.take_while(fits).last().unwrap_or(name.len())
        };
        for (j, (cache, line)) in texts
            .iter_mut()
            .zip([&name[..cut], &name[cut..]])
            .enumerate()
        {
            let text = cache.get_elided(cx.fonts(), line, &look::text(scale), room);
            let x = tile.center().x - text.size().width / 2.;
            let y = tile.max.y - 36. + j as f32 * 15.;
            let corner = Point::new(x.round(), y.round());
            mark_found(cx.list(), &text, corner, line, search, look::FOUND);
            cx.list().text(corner, &text, ink);
        }
    }
}
/// What is kept of a row or tile from frame to frame.
type Drawn = (IconText, [TextCache; 3]);
impl Widget for Grid {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let cells = self.cells();
        let columns = cells.columns(self.place.wide.get());
        let high = self.items().len().div_ceil(columns) as f32 * cells.high() + 12.;
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(high, high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let (items, cells) = (self.items(), self.cells());
        let search = self.place.search.get().to_lowercase();
        let chosen = self.place.chosen.get();
        let over = self.over.filter(|_| cx.is_hovered());
        let near = over.and_then(|p| cells.at(r, items.len(), p));
        let columns = cells.columns(r.width());
        let lines = items.len().div_ceil(columns);
        let seen = rows::range(&self.seen, r, cells.high(), lines);
        let seen = seen.start * columns..(seen.end * columns).min(items.len());
        if items.is_empty() {
            let slot = rows::slot(&mut self.slots, 0, &(0..1));
            let room = [r.x() + 16., r.max.x - 10.];
            let text = "Nothing is here.";
            rows::line(cx, &mut slot.1[0], text, room, r.y() + 20., look::WIRE);
        }
        for i in seen.clone() {
            let (item, cell) = (&items[i], cells.cell(r, i));
            let is_chosen = chosen.as_ref() == Some(&item.path);
            let ink = if is_chosen { Color::WHITE } else { look::TITLE };
            let slot = rows::slot(&mut self.slots, i, &seen);
            if cells.rows {
                rows::ground(cx, cell, is_chosen, near == Some(i));
                Self::row(cx, item, cell, &search, ink, slot);
                continue;
            }
            if is_chosen || near == Some(i) {
                let color = if is_chosen {
                    look::CHOSEN
                } else {
                    look::CANVAS
                };
                cx.list().fill_rounded_rect(cell, 5., color);
            }
            Self::tile(cx, item, cell, &search, ink, slot);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let (r, place) = (cx.rect(), self.place);
        match event {
            Event::PointerDown {
                position,
                button,
                clicks,
            } => {
                cx.request_focus();
                let items = untrack(|| self.items());
                let cells = untrack(|| self.cells());
                let entry = cells.at(r, items.len(), *position);
                let entry = entry.map(|i| items[i].clone());
                place.chosen.set(entry.as_ref().map(|e| e.path.clone()));
                match (button, entry) {
                    (PointerButton::Secondary, entry) => place.menu(cx, entry.as_ref(), *position),
                    (PointerButton::Primary, Some(entry)) if *clicks == 2 => place.open(cx, &entry),
                    (PointerButton::Primary, Some(entry)) => {
                        self.held = Some((entry, *position, false));
                    }
                    _ => {}
                }
            }
            Event::PointerMove { position } => {
                self.over = Some(*position);
                place.drag(&mut self.held, cx, *position);
                cx.request_paint();
            }
            Event::PointerUp { position, .. } => place.drop(&mut self.held, cx, *position),
            Event::WindowFocusLost => {
                self.held = None;
                place.document.carried.set(None);
            }
            // The wheel alone scrolls.
            Event::Scroll { delta, .. } if cx.modifiers().command() => {
                let by = match delta {
                    ScrollDelta::Lines { y, .. } => y * 0.1,
                    ScrollDelta::Pixels { y, .. } => y * 0.005,
                };
                let view = place.document.layout.files;
                let zoom = view.get_untracked().zoom + by;
                Zoom { view }.set(zoom);
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => {
                let chosen = place.chosen.get_untracked();
                let items = untrack(|| self.items());
                match items.iter().find(|e| Some(&e.path) == chosen.as_ref()) {
                    Some(entry) => place.open(cx, entry),
                    None => return Propagation::Continue,
                }
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Backspace) => {
                let folder = place.folder.get_untracked();
                place.go(parent(&folder));
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some("Files".into())
    }
    fn access_items(&self, rect: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        let (items, cells) = untrack(|| (self.items(), self.cells()));
        let item = |(i, e): (usize, &Entry)| AccessItem {
            role: Role::ListItem,
            label: e.name().into(),
            rect: cells.cell(rect, i),
            ..Default::default()
        };
        items.iter().enumerate().map(item).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_is_listed_without_what_does_not_belong_to_it() {
        let folder = tempfile::tempdir().unwrap();
        let at = |path: &str| folder.path().join(path);
        for path in ["scenes/deep", "target/debug", ".git"] {
            std::fs::create_dir_all(at(path)).unwrap();
        }
        for path in ["scenes/a.ascene", "ship.glb", "target/x.glb", ".hidden"] {
            std::fs::write(at(path), "").unwrap();
        }
        let files = Files::watch(folder.path());
        let all: Vec<_> = files.list().into_iter().map(|e| e.path).collect();
        assert_eq!(
            all,
            ["scenes", "scenes/deep", "scenes/a.ascene", "ship.glb"]
        );
        assert_eq!(files.with_endings(&["glb"]), ["ship.glb"]);
        // Only folders with something inside can be opened, and files count too.
        let rows = |opened: &[&str]| {
            let opened = opened.iter().map(|s| (*s).to_owned()).collect();
            let items = branches(files.list(), "game".into(), &opened);
            let rows = items.into_iter().map(|i| (i.name, i.depth, i.open));
            rows.collect::<Vec<_>>()
        };
        let row = |name: &str, depth, open| (name.to_owned(), depth, open);
        assert_eq!(rows(&[]), [row("game", 0, Some(false))]);
        assert_eq!(
            rows(&["", "scenes"]),
            [
                row("game", 0, Some(true)),
                row("scenes", 1, Some(true)),
                row("deep", 2, None),
                row("a.ascene", 2, None),
                row("ship.glb", 1, None),
            ]
        );
        let before = files.round();
        std::fs::write(at("b.glb"), "").unwrap();
        files.look();
        assert!(files.round() > before && files.with_endings(&["glb"]).len() == 2);
    }
}

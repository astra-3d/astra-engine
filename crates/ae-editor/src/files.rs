//! Opening and saving, the question before something is lost, and what is kept for the next
//! time.

use crate::code::Program;
use crate::dock::Kept;
use crate::document::Document;
use crate::look;
use astra::layout::{Align, Extent, SizeHint};
use astra::reactive::untrack;
use astra::render::Border;
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget, WidgetId,
};
use astra::widgets::{Button, Dialog, Flex, TextCache};
use astra::{Color, FileDialogMode, FileDialogRequest, NamedKey, Point, Rect};
use astra_engine_client::scene::{Patterns, SceneFile};
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// How many files the menu remembers.
const RECENT: usize = 10;
/// A copy is written once nothing has changed for this long.
const QUIET: Duration = Duration::from_millis(700);
/// Windows that can keep a copy at the same time.
const WINDOWS: u8 = 16;

fn request(document: Document, mode: FileDialogMode, title: &str) -> FileDialogRequest {
    // Beside the open scene, or else in the project.
    let project = document.files.get_untracked().folder.clone();
    let current = untrack(|| document.file()).unwrap_or(project);
    FileDialogRequest {
        title: title.into(),
        current,
        mode,
        filters: vec![(
            "Astra scene".into(),
            vec![SceneFile::EXTENSION.into(), Patterns::EXTENSION.into()],
        )],
    }
}

pub fn open(cx: &mut EventCx<'_>, document: Document) {
    before_leaving(cx, document, move |cx| {
        if let Some(path) = cx.pick_path(&request(document, FileDialogMode::Open, "Open a scene")) {
            load(cx, document, &path);
        }
    });
}
pub fn open_recent(cx: &mut EventCx<'_>, document: Document, path: PathBuf) {
    before_leaving(cx, document, move |cx| load(cx, document, &path));
}
fn load(cx: &mut EventCx<'_>, document: Document, path: &Path) {
    match SceneFile::read(path) {
        Ok(scene) => {
            document.replace(scene, Some(path.into()));
            if let Some(keeper) = document.keeper() {
                keeper.opened(path);
            }
        }
        Err(e) => Dialog::error(cx, &e.to_string()),
    }
}
/// Asks for the program that opens code.
pub fn choose_program(cx: &mut EventCx<'_>, document: Document) {
    let (folder, endings): (_, &[&str]) = if cfg!(target_os = "macos") {
        ("/Applications", &["app"])
    } else if cfg!(target_os = "windows") {
        ("C:\\Program Files", &["exe"])
    } else {
        ("/usr/bin", &[])
    };
    let endings: Vec<String> = endings.iter().map(|e| (*e).into()).collect();
    let request = FileDialogRequest {
        title: "Choose the program that opens scripts".into(),
        current: folder.into(),
        mode: FileDialogMode::Open,
        filters: if endings.is_empty() {
            vec![]
        } else {
            vec![("Programs".into(), endings)]
        },
    };
    if let Some(path) = cx.pick_path(&request) {
        document.write_code_with(Some(Program::at(path)));
    }
}
/// Puts a scene without a file into the window.
pub fn start(cx: &mut EventCx<'_>, document: Document, scene: impl Fn() -> SceneFile + 'static) {
    before_leaving(cx, document, move |_| document.replace(scene(), None));
}
/// Saves, and says whether it did.
pub fn save(cx: &mut EventCx<'_>, document: Document) -> bool {
    match untrack(|| document.file()) {
        Some(path) => save_to(cx, document, &path),
        None => save_as(cx, document),
    }
}
pub fn save_as(cx: &mut EventCx<'_>, document: Document) -> bool {
    let ask = request(document, FileDialogMode::Save, "Save the scene");
    match cx.pick_path(&ask) {
        Some(mut path) => {
            // Not every system adds it, and without it the file could not be opened again.
            if path.extension().is_none() {
                path.set_extension(SceneFile::EXTENSION);
            }
            save_to(cx, document, &path)
        }
        None => false,
    }
}
fn save_to(cx: &mut EventCx<'_>, document: Document, path: &Path) -> bool {
    match document.save(path) {
        Ok(()) => {
            if let Some(keeper) = document.keeper() {
                keeper.opened(path);
            }
            true
        }
        Err(e) => {
            Dialog::error(cx, &e);
            false
        }
    }
}

type Act = Rc<RefCell<Option<Box<dyn FnOnce(&mut EventCx<'_>)>>>>;
/// Does something that takes the scene away, after asking if it is not saved.
pub fn before_leaving(
    cx: &mut EventCx<'_>,
    document: Document,
    act: impl FnOnce(&mut EventCx<'_>) + 'static,
) {
    if !untrack(|| document.is_changed()) {
        return act(cx);
    }
    let owner = cx.id();
    let act: Act = Rc::new(RefCell::new(Some(Box::new(act))));
    let go = move |cx: &mut EventCx<'_>, act: &Act| {
        close(cx, owner);
        let act = act.borrow_mut().take();
        if let Some(act) = act {
            act(cx);
        }
    };
    let (first, second) = (Rc::clone(&act), act);
    let buttons = [
        Button::with_context("Don't save", move |cx| go(cx, &first)).into(),
        Button::with_context("Cancel", move |cx| close(cx, owner)).into(),
        Button::with_context("Save", move |cx| {
            if save(cx, document) {
                go(cx, &second);
            }
        })
        .primary()
        .into(),
    ];
    let row = Flex::row()
        .spacing(8.)
        .cross_align(Align::Center)
        .with(buttons);
    let name = untrack(|| document.title());
    let ask = Ask {
        owner,
        title: format!("Save the changes to {name}?"),
        texts: Default::default(),
        area: Rect::ZERO,
    };
    cx.open_layer(Element::new(ask).child(row));
}
fn close(cx: &mut EventCx<'_>, owner: WidgetId) {
    cx.close_own_layer();
    cx.set_focus(Some(owner));
}

/// A question over the whole window.
struct Ask {
    owner: WidgetId,
    title: String,
    texts: [TextCache; 2],
    area: Rect,
}
impl Widget for Ask {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus();
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let (wide, high) = (460_f32.min(r.width()), 150.);
        let corner = Point::new(r.center().x - wide / 2., r.center().y - high / 2.);
        self.area = Rect::from_xywh(corner.x.round(), corner.y.round(), wide, high);
        let size = cx.child_hints()[0].preferred();
        let (x, y) = (self.area.max.x - 20., self.area.max.y - 18.);
        cx.place_child(0, Rect::new(x - size.width, y - size.height, x, y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, Color::BLACK.with_alpha(0.5));
        cx.list().fill_rounded_rect(self.area, 8., look::BAR);
        let edge = Border::new(1., look::WIRE);
        cx.list().stroke_rounded_rect(self.area, 8., edge);
        let about = "What is not saved would be lost.";
        let lines = [
            (self.title.as_str(), look::title(), look::TITLE),
            (about, look::text(1.), look::LABEL),
        ];
        let mut y = self.area.y() + 22.;
        for (cache, (text, style, ink)) in self.texts.iter_mut().zip(lines) {
            let wide = self.area.width() - 40.;
            let text = cache.get_elided(cx.fonts(), text, &style, wide);
            cx.list()
                .text(Point::new(self.area.x() + 20., y), &text, ink);
            y += 28.;
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if let Event::Key(k) = event
            && k.pressed
            && k.key.is(NamedKey::Escape)
        {
            close(cx, self.owner);
        }
        // Nothing below hears anything while it is open.
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Dialog
    }
    fn label(&self) -> Option<String> {
        Some(self.title.clone())
    }
}

/// What a window hands over: the file it came from, and the scene.
type Unsaved = Option<(Option<PathBuf>, SceneFile)>;
/// Keeps a copy of what is not saved, because a window can be closed at any time, and the
/// list of files that were open.
pub struct Keeper {
    folder: PathBuf,
    send: RefCell<Option<Sender<Unsaved>>>,
    work: RefCell<Option<JoinHandle<()>>>,
    /// Held for as long as the window lives, so that no other one takes the same copy. The
    /// system lets go of it even after a crash.
    lock: RefCell<Option<File>>,
    copy: PathBuf,
}
impl Keeper {
    /// Finds a free place in a folder, and what was left there the last time.
    pub fn new(folder: PathBuf) -> Option<(Self, Unsaved)> {
        std::fs::create_dir_all(&folder).ok()?;
        let free = (0..WINDOWS).find_map(|i| {
            let copy = folder.join(format!("unsaved-{i}.txt"));
            Some((locked(&copy)?, copy))
        });
        let (lock, copy) = free?;
        let left = recovered(&copy);
        let keeper = Self {
            folder,
            send: RefCell::default(),
            work: RefCell::default(),
            lock: RefCell::new(Some(lock)),
            copy,
        };
        keeper.begin()?;
        Some((keeper, left))
    }
    fn begin(&self) -> Option<()> {
        let (send, receive) = channel();
        let copy = self.copy.clone();
        let work = std::thread::Builder::new().name("keeper".into());
        let work = work.spawn(move || keep(&receive, &copy)).ok()?;
        *self.send.borrow_mut() = Some(send);
        *self.work.borrow_mut() = Some(work);
        Some(())
    }
    /// Lets another window have the place of this one.
    pub fn give_away(&self) {
        self.finish();
        self.lock.borrow_mut().take();
    }
    /// Takes the place back. Without it nothing is kept.
    pub fn take_back(&self) {
        let lock = locked(&self.copy);
        if lock.is_some() {
            *self.lock.borrow_mut() = lock;
            let _ = self.begin();
        }
    }
    pub fn keep(&self, what: Unsaved) {
        if let Some(send) = &*self.send.borrow() {
            let _ = send.send(what);
        }
    }
    /// Waits until the last copy is written. Nothing is kept afterwards.
    pub fn finish(&self) {
        self.send.borrow_mut().take();
        if let Some(work) = self.work.borrow_mut().take() {
            let _ = work.join();
        }
    }
    /// Puts what was left over into a file of its own, which the list then has.
    pub fn put_aside(&self, scene: &SceneFile) -> bool {
        let since = std::time::SystemTime::UNIX_EPOCH.elapsed();
        let seconds = since.unwrap_or_default().as_secs();
        let path = self
            .folder
            .join(format!("Kept {seconds}.{}", SceneFile::EXTENSION));
        let written = scene.write(&path).is_ok();
        if written {
            self.opened(&path);
        }
        written
    }
    /// Keeps how the window is arranged.
    pub fn keep_layout(&self, kept: &Kept) {
        if let Ok(text) = serde_json::to_string_pretty(kept) {
            // Without it the window is arranged as at first, which nobody has to be told.
            let _ = write(&self.folder.join("layout.json"), text.as_bytes());
        }
    }
    /// Remembers which program opens code. Nothing stands for the system's.
    pub fn keep_program(&self, path: Option<&Path>) {
        let text = path.and_then(Path::to_str).unwrap_or_default();
        // Without it the first one that is found opens code the next time.
        let _ = write(&self.folder.join("code-editor.txt"), text.as_bytes());
    }
    /// The program that was chosen, if one ever was.
    pub fn program(&self) -> Option<Option<PathBuf>> {
        let text = std::fs::read_to_string(self.folder.join("code-editor.txt")).ok()?;
        let text = text.trim();
        Some((!text.is_empty()).then(|| text.into()))
    }
    pub fn layout(&self) -> Option<Kept> {
        let text = std::fs::read_to_string(self.folder.join("layout.json")).ok()?;
        serde_json::from_str(&text).ok()
    }
    fn list(&self) -> PathBuf {
        self.folder.join("recent.txt")
    }
    /// The files that were open, the last one first.
    pub fn recent(&self) -> Vec<PathBuf> {
        let text = std::fs::read_to_string(self.list()).unwrap_or_default();
        let lines = text.lines().filter(|l| !l.is_empty()).take(RECENT);
        lines.map(PathBuf::from).collect()
    }
    fn opened(&self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.into());
        let mut all = self.recent();
        all.retain(|p| *p != path);
        all.insert(0, path);
        all.truncate(RECENT);
        let lines = all.iter().filter_map(|p| p.to_str());
        let lines = lines.filter(|l| !l.contains('\n'));
        let text = lines.collect::<Vec<_>>().join("\n");
        // Without the list everything else works, so nobody has to be told.
        let _ = write(&self.list(), text.as_bytes());
    }
}
impl Drop for Keeper {
    fn drop(&mut self) {
        self.finish();
    }
}
/// Has a copy for itself, if no other window has it.
fn locked(copy: &Path) -> Option<File> {
    let lock = File::create(copy.with_extension("lock")).ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}
/// Writes the newest of what comes once it gets quiet, so that dragging costs nothing.
fn keep(receive: &Receiver<Unsaved>, copy: &Path) {
    while let Ok(mut newest) = receive.recv() {
        let mut goes_on = true;
        while goes_on {
            match receive.recv_timeout(QUIET) {
                Ok(newer) => newest = newer,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => goes_on = false,
            }
        }
        let _ = match newest {
            None => std::fs::remove_file(copy).map_err(|e| e.to_string()),
            Some((file, scene)) => {
                let file = file.as_ref().and_then(|f| f.to_str());
                let file = file.filter(|f| !f.contains('\n')).unwrap_or_default();
                write(copy, format!("{file}\n{}", scene.to_text()).as_bytes())
            }
        };
    }
}
fn recovered(copy: &Path) -> Unsaved {
    // Our own file, but others can write there too. The scene checks everything.
    let small = std::fs::metadata(copy).is_ok_and(|m| m.len() < 65 << 20);
    let text = small
        .then(|| std::fs::read_to_string(copy).ok())
        .flatten()?;
    let (file, scene) = text.split_once('\n')?;
    let file = (!file.is_empty()).then(|| PathBuf::from(file));
    Some((file, SceneFile::from_text(scene).ok()?))
}
/// Writes a file. A crash in the middle leaves the old one as it was.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let beside = path.with_extension("new");
    std::fs::write(&beside, bytes)
        .and_then(|()| std::fs::rename(&beside, path))
        .map_err(|e| e.to_string())
}
/// The folder for what the program keeps, where each system wants it.
pub fn folder() -> Option<PathBuf> {
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(target_os = "windows") {
        from("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        from("HOME")?.join("Library/Application Support")
    } else {
        from("XDG_STATE_HOME").or_else(|| Some(from("HOME")?.join(".local/state")))?
    };
    folder.is_absolute().then(|| folder.join("Astra Engine"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_saved_is_there_the_next_time() {
        let folder = tempfile::tempdir().unwrap();
        let (keeper, left) = Keeper::new(folder.path().into()).unwrap();
        assert!(left.is_none());
        // Another window has a place of its own.
        let (other, left) = Keeper::new(folder.path().into()).unwrap();
        assert!(left.is_none());
        drop(other);
        let file = PathBuf::from("/some/where.ascene");
        let scene = crate::bars::first(&astra_engine_client::scene::PartKinds::default());
        keeper.keep(Some((Some(file.clone()), scene.clone())));
        // The window closes, whatever closed it.
        drop(keeper);
        let (keeper, left) = Keeper::new(folder.path().into()).unwrap();
        assert_eq!(left, Some((Some(file), scene.clone())));
        // After saving there is nothing to keep.
        keeper.keep(None);
        let [a, b] = ["a.ascene", "b.ascene"].map(|n| folder.path().join(n));
        for file in [&a, &b, &a] {
            keeper.opened(file);
        }
        assert_eq!(keeper.recent(), [a, b]);
        assert!(keeper.put_aside(&scene));
        assert_eq!(keeper.recent().len(), 3);
        let (_, dock) = crate::dock::Dock::presets().into_iter().last().unwrap();
        let layout = crate::dock::Layout::new(dock, &[]);
        keeper.keep_layout(&layout.kept());
        // Another window can take the place, and gives it back.
        keeper.give_away();
        keeper.keep(Some((None, scene.clone())));
        let (next, left) = Keeper::new(folder.path().into()).unwrap();
        assert!(left.is_none() && next.copy == keeper.copy);
        drop(next);
        keeper.take_back();
        assert_eq!(keeper.layout(), Some(layout.kept()));
        drop(keeper);
        assert!(Keeper::new(folder.path().into()).unwrap().1.is_none());
    }
}

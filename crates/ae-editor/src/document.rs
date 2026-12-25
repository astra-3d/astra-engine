//! The open scene with its history. Every edit goes through it.

use crate::build::{Builder, State};
use crate::code::Program;
use crate::dock::{Dock, Layout, Pane};
use crate::eye::Eye;
use crate::files::Keeper;
use crate::project::Files;
use crate::stage::{Running, Stage, guard};
use astra::reactive::{Signal, batch, effect, signal, untrack};
use astra::{Point, Rect};
use astra_engine_client::math::{Affine3A, Quat};
use astra_engine_client::prelude::Vec3;
use astra_engine_client::render::Shows;
use astra_engine_client::scene::{
    Object, ObjectId, Part, PartKinds, Patterns, Place, SceneFile, Value,
};
use astra_engine_client::script::{Control, Controls};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Steps that can be undone.
const STEPS: usize = 300;
/// Changes of one thing that follow each other faster than this are one step to undo.
const TOGETHER: Duration = Duration::from_millis(800);

#[derive(Default)]
struct History {
    past: Vec<Rc<SceneFile>>,
    future: Vec<Rc<SceneFile>>,
}

/// What the handles over the scene do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Turn,
    Size,
}

/// How the scene is looked at.
#[derive(Clone, Copy)]
pub struct Sight {
    pub eye: Signal<Eye>,
    pub tool: Signal<Tool>,
    /// The panel whose mode is on, or none while things are selected and moved.
    pub mode: Signal<Option<&'static str>>,
    /// What a panel has given the pointer, in place of the tool.
    pub held: Signal<crate::held::InHand>,
    /// Handles go along the axes of the world, and not those of the object.
    pub world: Signal<bool>,
    /// Handles go in steps.
    pub snap: Signal<bool>,
    pub grid: Signal<bool>,
    /// Icons for lamps, cameras and other things without a shape.
    pub signs: Signal<bool>,
    /// What the picture shows, such as the triangles.
    pub shows: Signal<Shows>,
    /// Numbers over the picture.
    pub numbers: Signal<bool>,
    /// Lines that scripts draw over the game.
    pub sketch: Signal<bool>,
    /// Where the picture is in the window. Empty while it is hidden.
    pub area: Signal<Rect>,
}

impl Sight {
    /// Leaves the mode, and puts away what a panel has given the pointer.
    pub fn leave(self) {
        batch(|| {
            self.mode.set_if_changed(None);
            self.held.set(None);
        });
    }
    /// Takes another tool, and leaves the mode.
    pub fn take(self, tool: Tool) {
        batch(|| {
            self.leave();
            self.tool.set(tool);
        });
    }
    /// Whether the pointer has this tool. It is followed.
    pub fn has(self, tool: Tool) -> bool {
        self.tool.get() == tool && self.held.with(Option::is_none)
    }
}

/// Something that is dragged from one panel to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    /// A file, as the project names it.
    pub path: String,
    pub at: Point,
}

/// Everything about the open scene. Cheap to copy, as it holds only signals.
#[derive(Clone, Copy)]
pub struct Document {
    pub project: Signal<Rc<crate::Project>>,
    scene: Signal<Rc<SceneFile>>,
    /// What is selected. The last one is the one that panels show.
    pub selection: Signal<Vec<ObjectId>>,
    /// Objects whose children are hidden in the list.
    pub closed: Signal<BTreeSet<ObjectId>>,
    pub sight: Sight,
    pub layout: Layout,
    pub carried: Signal<Option<Carried>>,
    history: Signal<History>,
    /// What was changed last, and when.
    last: Signal<Option<(String, Instant)>>,
    saved: Signal<Rc<SceneFile>>,
    file: Signal<Option<PathBuf>>,
    note: Signal<Option<String>>,
    keeper: Signal<Option<Rc<Keeper>>>,
    stage: Signal<Arc<Mutex<Stage>>>,
    /// Goes up when the stage has something new to show.
    pub shown: Signal<u32>,
    /// Goes up while the picture of the same scene still becomes finer.
    pub settles: Signal<u32>,
    /// Goes up with every frame of the game.
    pub frames: Signal<u32>,
    pub running: Signal<Running>,
    kinds: Signal<Rc<PartKinds>>,
    /// The files of objects that the scene links to.
    patterns: Signal<Rc<RefCell<Patterns>>>,
    pub files: Signal<Rc<Files>>,
    /// Goes up when files of the project, or lines of the console, are others.
    pub files_round: Signal<u64>,
    pub log_round: Signal<u64>,
    /// Goes up a few times in a second while a game runs, for numbers that change all the time.
    pub pulse: Signal<u32>,
    /// What the player can do, or why the file cannot be used.
    pub controls: Signal<Result<Vec<Control>, String>>,
    builder: Signal<Option<Arc<Builder>>>,
    /// What opens code.
    pub program: Signal<Option<Program>>,
    /// How far the scripts are.
    pub scripts: Signal<State>,
    /// Somebody wants to play, but the scripts are not ready.
    pub waits: Signal<bool>,
}

impl Document {
    /// Without a scene, it begins with [a small one](crate::bars::first).
    pub fn new(
        project: &crate::Project,
        scene: impl Into<Option<SceneFile>>,
        file: Option<PathBuf>,
    ) -> Self {
        let mut stage = Stage::new(project);
        let kinds = stage.kinds();
        let scene = scene.into();
        let scene = Rc::new(scene.unwrap_or_else(|| crate::bars::first(&kinds)));
        let is_pattern = file.as_deref().is_some_and(crate::project::is_pattern_file);
        stage.show(&scene, is_pattern);
        let [(_, dock), ..] = Dock::presets();
        let layout = Layout::new(dock, &project.panels);
        let document = Self {
            project: signal(Rc::new(project.clone())),
            saved: signal(Rc::clone(&scene)),
            selection: signal(vec![]),
            closed: signal(BTreeSet::new()),
            sight: Sight {
                eye: signal(Eye::framing(stage.bounds(None)).nearer()),
                tool: signal(Tool::Move),
                mode: layout.mode,
                held: signal(None),
                world: signal(true),
                snap: signal(false),
                grid: signal(true),
                signs: signal(true),
                shows: signal(Shows::Light),
                numbers: signal(false),
                sketch: signal(true),
                area: signal(Rect::ZERO),
            },
            layout,
            carried: signal(None),
            history: signal(History::default()),
            last: signal(None),
            file: signal(file),
            note: signal(None),
            keeper: signal(None),
            stage: signal(Arc::new(Mutex::new(stage))),
            shown: signal(0),
            settles: signal(0),
            frames: signal(0),
            running: signal(Running::No),
            kinds: signal(Rc::new(kinds)),
            patterns: signal(Rc::default()),
            files: signal(Rc::new(Files::watch(&project.folder))),
            files_round: signal(0),
            log_round: signal(0),
            pulse: signal(0),
            controls: signal(crate::controls::read(&project.folder)),
            builder: signal(None),
            program: signal(None),
            scripts: signal(State::Current),
            waits: signal(false),
            scene: signal(scene),
        };
        // The stage follows, whoever changes the scene.
        effect(move || {
            let scene = document.scene.get();
            untrack(|| {
                let is_pattern = document.is_pattern();
                document.stage(|s| s.show(&scene, is_pattern));
                document.shown.update(|s| *s = s.wrapping_add(1));
            });
        });
        // While a game runs, what is selected tells what it thinks.
        effect(move || {
            let (selected, _) = (document.selection.get(), document.running.get());
            untrack(|| document.stage(|s| s.watch(&selected)));
        });
        document
    }
    pub fn stage_arc(self) -> Arc<Mutex<Stage>> {
        self.stage.get_untracked()
    }
    /// Asks for one more picture if the next one would be finer.
    pub fn refine(self) -> bool {
        let goes_on = self.stage(|s| s.is_settling());
        if goes_on {
            self.settles.update(|n| *n = n.wrapping_add(1));
        }
        goes_on
    }
    /// Asks the engine something. No signal may be set inside, as others ask it too.
    pub fn stage<R>(self, ask: impl FnOnce(&mut Stage) -> R) -> R {
        let stage = self.stage_arc();
        let mut stage = stage.lock().unwrap_or_else(PoisonError::into_inner);
        ask(&mut stage)
    }
    pub fn kinds(self) -> Rc<PartKinds> {
        self.kinds.get_untracked()
    }

    /// From now on, scripts are built when they change.
    pub fn build_with(self, builder: Arc<Builder>) {
        self.scripts.set(builder.state());
        self.builder.set(Some(builder));
    }
    pub fn builder(self) -> Option<Arc<Builder>> {
        self.builder.get_untracked()
    }
    pub fn open_code(self, file: &Path, line: u32) {
        let program = self.program.get_untracked();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        match crate::code::open(program.as_ref(), file, line) {
            Ok(program) => self.tell(format!("Opened {name} in {program}")),
            Err(e) => self.tell(e),
        }
    }
    /// From now on this program opens code, or the system's for text.
    pub fn write_code_with(self, program: Option<Program>) {
        if let Some(keeper) = self.keeper() {
            keeper.keep_program(program.as_ref().map(|p| &*p.path));
        }
        self.program.set(program);
    }
    /// Writes a new script and opens it, and gives it to the selected objects if they want it.
    pub fn new_script(self, name: &str, for_selected: bool) {
        let files = self.files.get_untracked();
        match crate::code::create(&files.folder, name) {
            Ok(new) => {
                files.look();
                self.files_round.set(files.round());
                if for_selected {
                    let ids = self.selected();
                    self.change(|s| {
                        for id in ids {
                            if let Some(object) = s.get_mut(id) {
                                object.parts.push(Part::new(&new.name));
                            }
                        }
                    });
                }
                self.open_code(&new.file, 1);
            }
            Err(e) => self.tell(e),
        }
    }

    /// The scene as it is in its file.
    pub fn saved(self) -> Rc<SceneFile> {
        self.saved.get_untracked()
    }
    /// The last steps that can be undone, and those that can be done again.
    pub fn steps(self, most: usize) -> [Vec<SceneFile>; 2] {
        untrack(|| {
            self.history.with(|h| {
                [&h.past, &h.future].map(|steps| {
                    let last = &steps[steps.len().saturating_sub(most)..];
                    last.iter().map(|s| (**s).clone()).collect()
                })
            })
        })
    }
    /// Takes over what another window has done with this scene.
    pub fn recall(self, saved: Option<SceneFile>, steps: [Vec<SceneFile>; 2]) {
        if let Some(saved) = saved {
            self.saved.set(Rc::new(saved));
        }
        let [past, future] = steps.map(|steps| steps.into_iter().map(Rc::new).collect());
        self.history.set(History { past, future });
    }

    /// From now on, what is not saved is kept for the next time.
    pub fn keep(self, keeper: Rc<Keeper>) {
        let program = match keeper.program() {
            Some(chosen) => chosen.map(Program::at),
            None => crate::code::programs().into_iter().next(),
        };
        self.program.set(program);
        self.keeper.set(Some(keeper));
        self.remember();
    }
    pub fn keeper(self) -> Option<Rc<Keeper>> {
        self.keeper.get_untracked()
    }
    fn remember(self) {
        if let Some(keeper) = self.keeper() {
            let scene = self.now();
            let changed = scene != self.saved.get_untracked();
            keeper.keep(changed.then(|| (self.file.get_untracked(), (*scene).clone())));
        }
    }
    /// Puts another scene into the window.
    pub fn replace(self, scene: SceneFile, file: Option<PathBuf>) {
        self.stop();
        let scene = Rc::new(scene);
        batch(|| {
            self.selection.set(vec![]);
            self.closed.set(BTreeSet::new());
            self.history.set(History::default());
            self.last.set(None);
            self.saved.set(Rc::clone(&scene));
            self.file.set(file);
            self.note.set(None);
            self.scene.set(scene);
        });
        self.see_all();
        self.remember();
    }
    /// Makes this count as never saved, as it is what was left over from the last time.
    pub fn unsaved(self) {
        let mut other = SceneFile::default();
        other.add("", None, vec![]);
        self.saved.set(Rc::new(other));
        self.tell("This was not saved last time, so it was kept for you.");
        self.remember();
    }
    pub fn save(self, path: &Path) -> Result<(), String> {
        let scene = self.now();
        let is_pattern = crate::project::is_pattern_file(path);
        if is_pattern
            && scene
                .objects()
                .iter()
                .filter(|o| o.parent.is_none())
                .count()
                != 1
        {
            return Err("Put everything inside of one object first, as this file is one.".into());
        }
        scene.write(path).map_err(|e| e.to_string())?;
        self.saved.set(scene);
        self.file.set(Some(path.into()));
        if is_pattern {
            self.refresh_files();
        }
        self.tell(format!("Saved {}", path.display()));
        self.remember();
        Ok(())
    }
    pub fn file(self) -> Option<PathBuf> {
        self.file.get()
    }
    pub fn is_changed(self) -> bool {
        self.scene.get() != self.saved.get()
    }
    pub fn title(self) -> String {
        let file = self.file.get();
        let name = file.as_ref().and_then(|f| f.file_stem());
        name.map_or_else(|| "Untitled".into(), |n| n.to_string_lossy().into_owned())
    }
    /// Says something until something else happens.
    pub fn tell(self, text: impl Into<String>) {
        self.note.set(Some(text.into()));
    }
    pub fn note(self) -> Option<String> {
        self.note.get()
    }

    /// The scene, for something that has to follow it.
    pub fn scene(self) -> Rc<SceneFile> {
        self.scene.get()
    }
    /// The scene as it is now.
    pub fn now(self) -> Rc<SceneFile> {
        self.scene.get_untracked()
    }
    /// An object, with everything that it has from its file.
    pub fn object(self, id: ObjectId) -> Option<Object> {
        let object = self.scene.with(|s| s.get(id).cloned())?;
        Some(match self.pattern_of(&object) {
            Some(first) => object.over(&first),
            None => object,
        })
    }
    fn read_pattern(self, path: &str) -> Option<Arc<SceneFile>> {
        let folder = self.files.get_untracked().folder.clone();
        self.patterns.get().borrow_mut().get(&folder, path)
    }
    /// The first object in the file that an object is linked to.
    /// The same for an object of the scene.
    pub fn pattern(self, id: ObjectId) -> Option<Object> {
        let scene = self.now();
        untrack(|| self.pattern_of(scene.get(id)?))
    }
    fn pattern_of(self, object: &Object) -> Option<Object> {
        let file = self.read_pattern(object.pattern.as_deref()?)?;
        file.objects().iter().find(|o| o.parent.is_none()).cloned()
    }
    /// Whether the window shows the file of an object and not a scene.
    pub fn is_pattern(self) -> bool {
        let file = self.file.get_untracked();
        file.as_deref().is_some_and(crate::project::is_pattern_file)
    }
    /// Changes the controls of the project, and those of a game that runs.
    pub fn change_controls(self, change: impl FnOnce(&mut Vec<Control>)) {
        let Ok(mut all) = self.controls.get_untracked() else {
            return;
        };
        change(&mut all);
        let folder = self.files.get_untracked().folder.clone();
        match Controls::write(&folder, &all) {
            Ok(()) => {
                self.controls.set(Ok(all));
                self.stage(Stage::refresh);
            }
            Err(e) => self.tell(format!("The controls are not saved: {e}")),
        }
    }
    /// Files of objects, or the controls, may have changed.
    pub fn refresh_files(self) {
        self.stage(Stage::refresh);
        let controls = crate::controls::read(&self.files.get_untracked().folder);
        if !crate::controls::is_same(self, &controls) {
            self.controls.set(controls);
        }
        batch(|| {
            self.patterns.set(Rc::default());
            self.shown.update(|s| *s = s.wrapping_add(1));
        });
    }
    /// Puts the active object into a file of its own and lets it be a link to that.
    pub fn make_pattern(self) {
        let scene = self.now();
        let Some(id) = untrack(|| self.active()) else {
            return;
        };
        let (Some(object), Some(pattern)) = (scene.get(id), scene.to_pattern(id)) else {
            return;
        };
        let files = self.files.get_untracked();
        let name: String = (object.name.chars())
            .map(|c| {
                if c.is_alphanumeric() || "-_ ".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let name = Some(name.trim())
            .filter(|n| !n.is_empty())
            .unwrap_or("Object");
        let folder = files.folder.join("objects");
        let ending = Patterns::EXTENSION;
        let names = std::iter::once(name.to_owned()).chain((2..).map(|i| format!("{name} {i}")));
        let mut free = names.map(|n| format!("{n}.{ending}"));
        let name = free.find(|n| !folder.join(n).exists()).unwrap_or_default();
        let written = std::fs::create_dir_all(&folder).map_err(|e| e.to_string());
        let written =
            written.and_then(|()| pattern.write(folder.join(&name)).map_err(|e| e.to_string()));
        if let Err(e) = written {
            return self.tell(format!("The object has no file: {e}"));
        }
        self.refresh_files();
        self.change(|s| s.link(id, &format!("objects/{name}")));
        files.look();
        self.files_round.set(files.round());
        self.tell(format!(
            "It is in objects/{name} now. Drag that into scenes for more of it."
        ));
    }
    /// Makes ordinary objects out of the selected links.
    pub fn unlink(self) {
        let ids = self.selected();
        self.change(|s| {
            for id in ids {
                let path = s.get(id).and_then(|o| o.pattern.clone());
                if let Some(pattern) = path.and_then(|p| untrack(|| self.read_pattern(&p))) {
                    s.unlink(id, &pattern);
                }
            }
        });
    }
    /// The object that panels show.
    pub fn active(self) -> Option<ObjectId> {
        self.selection.with(|s| s.last().copied())
    }
    pub fn selected(self) -> Vec<ObjectId> {
        self.selection.get_untracked()
    }
    pub fn select(self, ids: Vec<ObjectId>) {
        // Whoever selects something wants to see it in the list.
        let scene = self.now();
        let mut closed = self.closed.get_untracked();
        for id in &ids {
            let mut parent = scene.get(*id).and_then(|o| o.parent);
            while let Some(id) = parent {
                closed.remove(&id);
                parent = scene.get(id).and_then(|o| o.parent);
            }
        }
        batch(|| {
            self.closed.set_if_changed(closed);
            self.selection.set_if_changed(ids);
        });
        self.settle();
    }
    /// Adds one to the selection or takes it out.
    pub fn toggle(self, id: ObjectId) {
        let mut ids = self.selected();
        let before = ids.len();
        ids.retain(|i| *i != id);
        if ids.len() == before {
            ids.push(id);
        }
        self.select(ids);
    }
    pub fn select_all(self) {
        self.select(self.now().objects().iter().map(|o| o.id).collect());
    }

    pub fn can(self) -> [bool; 2] {
        self.history
            .with(|h| [!h.past.is_empty(), !h.future.is_empty()])
    }
    /// Changes the scene, as a step that can be undone.
    pub fn change<R>(self, change: impl FnOnce(&mut SceneFile) -> R) -> R {
        self.settle();
        self.edit(false, change)
    }
    /// Changes something that keeps changing, such as a number that is dragged. What goes on
    /// with the same name is one step.
    pub fn adjust<R>(self, what: &str, change: impl FnOnce(&mut SceneFile) -> R) -> R {
        let now = Instant::now();
        let last = self.last.get_untracked();
        let goes_on = last.is_some_and(|(w, at)| w == what && now - at < TOGETHER);
        self.last.set(Some((what.into(), now)));
        self.edit(goes_on, change)
    }
    /// The next change is a step of its own.
    pub fn settle(self) {
        self.last.set(None);
    }
    fn edit<R>(self, goes_on: bool, change: impl FnOnce(&mut SceneFile) -> R) -> R {
        let before = self.now();
        let mut scene = (*before).clone();
        let result = change(&mut scene);
        if scene != *before {
            self.look_after(&before, &mut scene);
            self.history.update(|h| {
                if !goes_on {
                    if h.past.len() == STEPS {
                        h.past.remove(0);
                    }
                    h.past.push(before);
                }
                h.future.clear();
            });
            self.put(Rc::new(scene));
        }
        result
    }
    /// Lets scripts correct what somebody has just changed.
    fn look_after(self, before: &SceneFile, scene: &mut SceneFile) {
        let kinds = self.kinds();
        let mut all = vec![];
        for object in scene.objects() {
            let old = before.get(object.id);
            if old.is_some_and(|o| o.parts == object.parts) {
                continue;
            }
            let is_new = |part: &&Part| old.and_then(|o| o.part(&part.kind)) != Some(*part);
            let changed = object.parts.iter().filter(is_new);
            let changed: Vec<String> = changed.map(|p| p.kind.clone()).collect();
            let pattern = untrack(|| self.pattern_of(object));
            let full = pattern
                .as_ref()
                .map_or_else(|| object.clone(), |p| object.over(p));
            match guard(|| kinds.look_after(full, &changed)) {
                Ok(changes) if changes.is_empty() => {}
                Ok(changes) => all.push((object.id, pattern, changes)),
                Err(e) => crate::log::say(crate::log::Level::ERROR, "editor", e),
            }
        }
        for (id, pattern, changes) in all {
            for change in changes {
                let object = scene.get_mut(id);
                let part = object.and_then(|o| o.own_part(&change.part, pattern.as_ref()));
                if let Some(part) = part {
                    part.settings.insert(change.key, change.value);
                }
            }
        }
    }
    fn put(self, scene: Rc<SceneFile>) {
        batch(|| {
            let mut selection = self.selected();
            selection.retain(|id| scene.get(*id).is_some());
            self.selection.set_if_changed(selection);
            self.note.set(None);
            self.scene.set(scene);
        });
        self.remember();
    }
    fn travel(self, back: bool) {
        let now = self.now();
        let mut there = None;
        self.history.update(|h| {
            let (from, to) = if back {
                (&mut h.past, &mut h.future)
            } else {
                (&mut h.future, &mut h.past)
            };
            there = from.pop();
            if there.is_some() {
                to.push(now);
            }
        });
        if let Some(scene) = there {
            self.settle();
            self.put(scene);
        }
    }
    pub fn undo(self) {
        self.step_back(true);
    }
    pub fn redo(self) {
        self.step_back(false);
    }
    fn step_back(self, back: bool) {
        // Who paints wants the last stroke back, and not what was done before.
        let held = self.sight.held.get_untracked();
        if !held.is_some_and(|(_, held)| held.step(back)) {
            self.travel(back);
        }
    }

    /// Puts a part on an object, with those that go along with it unless something in the object
    /// has them.
    pub fn give(self, scene: &mut SceneFile, id: ObjectId, part: Part) {
        let kinds = self.kinds();
        let within = scene.with_children(&[id]);
        let has = |key: &str| {
            let mut all = scene.objects().iter().filter(|o| within.contains(&o.id));
            all.any(|o| o.part(key).is_some())
        };
        let company = kinds.company(&part.kind).filter(|k| !has(k.key));
        let company: Vec<Part> = company.map(|k| Part::new(k.key)).collect();
        if let Some(object) = scene.get_mut(id) {
            object.parts.push(part);
            object.parts.extend(company);
        }
    }
    /// Adds an object and selects it. Without a place it stands in the middle of the view.
    pub fn add(self, name: &str, parts: Vec<Part>, parent: Option<ObjectId>, at: Option<Vec3>) {
        let at = at.unwrap_or_else(|| self.sight.eye.get_untracked().target);
        let round = at.to_array().map(|v| (v * 100.).round() / 100.);
        let id = self.change(|s| {
            let name = s.free_name(name, parent);
            let id = s.add(&name, parent, vec![]);
            for part in parts {
                self.give(s, id, part);
            }
            if let Some(object) = s.get_mut(id)
                && parent.is_none()
            {
                object.place = Place::at(round);
            }
            id
        });
        self.select(vec![id]);
    }
    /// Adds a file of the project to the scene, if it can be in one.
    pub fn add_file(self, path: &str, at: Option<Vec3>) {
        let name = Path::new(path).file_stem().unwrap_or_default();
        if crate::project::is_pattern(path) {
            let own = self.file.get_untracked();
            let full = self.files.get_untracked().folder.join(path);
            if own.is_some_and(|own| own == full) {
                return self.tell("An object cannot be inside of itself.");
            }
            let parent = self
                .is_pattern()
                .then(|| self.now().objects().first().map(|o| o.id));
            self.add(&name.to_string_lossy(), vec![], parent.flatten(), at);
            // One step to undo, together with adding it.
            let ids = self.selected();
            self.edit(true, |s| {
                for id in ids {
                    s.link(id, path);
                }
            });
            return;
        }
        if !crate::project::is_model(path) {
            self.tell("Only models and objects can be put into a scene.");
            return;
        }
        let part = Part::new("shape")
            .with("form", Value::Text("Model".into()))
            .with("model", Value::Text(path.into()));
        self.add(&name.to_string_lossy(), vec![part], None, at);
    }
    pub fn delete(self) {
        let ids = self.selected();
        self.change(|s| s.remove(&ids));
    }
    pub fn duplicate(self) {
        let ids = self.now().roots_of(&self.selected());
        let new = self.change(|s| {
            let mut new = vec![];
            for id in ids {
                let parent = s.get(id).and_then(|o| o.parent);
                let place = s.get(id).map(|o| o.place).unwrap_or_default();
                let copy = s.part_of(&[id]);
                for id in s.add_all(&copy, parent) {
                    // Beside its brother, and so within the same parent.
                    if let Some(object) = s.get_mut(id) {
                        object.place = place;
                    }
                    new.push(id);
                }
            }
            new
        });
        self.select(new);
    }
    pub fn copied(self) -> Option<String> {
        let ids = self.selected();
        (!ids.is_empty()).then(|| self.now().part_of(&ids).to_text())
    }
    pub fn paste(self, text: &str) {
        let Ok(copy) = SceneFile::from_text(text) else {
            self.tell("There is no object to paste.");
            return;
        };
        let new = self.change(|s| s.add_all(&copy, None));
        self.select(new);
    }
    /// Puts what is selected into a new object in its middle.
    pub fn group(self) {
        let ids = self.now().roots_of(&self.selected());
        if ids.is_empty() {
            return;
        }
        let group = self.change(|s| {
            let parents: Vec<_> = ids
                .iter()
                .map(|id| s.get(*id).and_then(|o| o.parent))
                .collect();
            let parent = parents[0].filter(|p| parents.iter().all(|o| *o == Some(*p)));
            let places = ids.iter().map(|id| Vec3::from(s.in_world(*id).translation));
            let middle = places.sum::<Vec3>() / ids.len() as f32;
            let name = s.free_name("Group", parent);
            let group = s.add(&name, parent, vec![]);
            s.place_in_world(group, Affine3A::from_translation(middle));
            s.put(&ids, Some(group), None);
            group
        });
        self.select(vec![group]);
    }
    /// Turns the selected objects on, or off if the last one is on.
    pub fn switch(self, ids: &[ObjectId]) {
        self.change(|s| {
            let last = ids.last().and_then(|id| s.get(*id));
            let off = last.is_some_and(|o| !o.off);
            for id in ids {
                if let Some(object) = s.get_mut(*id) {
                    object.off = off;
                }
            }
        });
    }
    /// Changes a part of all selected objects that have one of this kind.
    pub fn set_part(self, what: &str, kind: &str, change: impl Fn(&mut Part)) {
        let ids = self.selected();
        self.adjust(&format!("{kind} {what} {ids:?}"), |s| {
            for id in &ids {
                let first = s.get(*id).and_then(|o| untrack(|| self.pattern_of(o)));
                let object = s.get_mut(*id);
                if let Some(part) = object.and_then(|o| o.own_part(kind, first.as_ref())) {
                    change(part);
                }
            }
        });
    }
    /// Changes the places of all selected objects.
    pub fn set_place(self, what: &str, change: impl Fn(&mut Place)) {
        let ids = self.selected();
        self.adjust(&format!("place {what} {ids:?}"), |s| {
            for id in &ids {
                if let Some(object) = s.get_mut(*id) {
                    change(&mut object.place);
                }
            }
        });
    }

    /// Shows what is selected, or everything.
    pub fn focus(self) {
        let ids = self.selected();
        if ids.is_empty() {
            return self.see_all();
        }
        let bounds = self.stage(|s| s.bounds(Some(&ids)));
        self.look_at(bounds);
    }
    pub fn see_all(self) {
        let new = Eye::framing(self.stage(|s| s.bounds(None))).nearer();
        self.sight
            .eye
            .update(|eye| (eye.target, eye.distance) = (new.target, new.distance));
    }
    fn look_at(self, bounds: [Vec3; 2]) {
        self.sight.eye.update(|eye| {
            let new = Eye::framing(bounds);
            (eye.target, eye.distance) = (new.target, new.distance);
        });
    }
    /// Gives the last selected camera the view of the editor.
    pub fn align_with_view(self) {
        let Some(id) = self.active() else { return };
        let eye = self.sight.eye.get_untracked();
        let turn = Quat::from_rotation_y(eye.yaw) * Quat::from_rotation_x(-eye.pitch);
        self.change(|s| {
            let scale = s.in_world(id).to_scale_rotation_translation().0;
            let place = Affine3A::from_scale_rotation_translation(scale, turn, eye.position());
            s.place_in_world(id, place);
        });
    }

    /// Starts the game with the scene as it is, or stops it.
    pub fn play(self) {
        if self.running.get_untracked() != Running::No {
            return self.stop();
        }
        if self.waits.get_untracked() {
            self.waits.set(false);
            return self.tell("The game does not start.");
        }
        // Nobody should wonder why a change does nothing.
        let scripts = self.builder().map_or(State::Current, |b| b.check());
        self.scripts.set_if_changed(scripts.clone());
        match scripts {
            State::Current => {}
            State::Building | State::Ready(_) => {
                self.waits.set(true);
                return self.tell("The game starts as soon as the scripts are ready.");
            }
            State::Wrong => {
                self.layout.show(Pane::Console);
                return self.tell("The scripts have mistakes. The console says where.");
            }
        }
        self.start();
    }
    /// Starts the game with the scripts that this program has.
    pub fn start(self) {
        let folder = self.files.get_untracked().folder.clone();
        let path = self.file.get_untracked().and_then(|file| {
            let parts = file.strip_prefix(&folder).ok()?.iter();
            Some(
                parts
                    .map(|p| p.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            )
        });
        let started = self.stage(|stage| stage.play(path.unwrap_or_default()));
        match started {
            Ok(()) => {
                self.running.set(Running::Yes);
                self.layout.show(Pane::Game);
            }
            Err(e) => self.fail(&e),
        }
    }
    pub fn stop(self) {
        if self.running.get_untracked() == Running::No {
            return;
        }
        self.stage(Stage::stop);
        self.running.set(Running::No);
        self.shown.update(|s| *s = s.wrapping_add(1));
        self.layout.show(Pane::Scene);
    }
    pub fn pause(self) {
        self.running.update(|r| {
            *r = match r {
                Running::Yes => Running::Paused,
                Running::Paused => Running::Yes,
                Running::No => Running::No,
            }
        });
        let waits = self.running.get_untracked() == Running::Paused;
        self.stage(|s| s.hold(waits));
    }
    /// Runs one tick, and pauses.
    pub fn step(self) {
        if self.running.get_untracked() != Running::No {
            if self.running.get_untracked() == Running::Yes {
                self.stage(|s| s.hold(true));
            }
            self.running.set(Running::Paused);
            self.advance(None);
        }
    }
    /// Lets the game go on for a time, or by one tick.
    pub fn advance(self, elapsed: Option<Duration>) {
        let went = self.stage(|s| s.advance(elapsed));
        match went {
            Ok(true) => self.frames.update(|s| *s = s.wrapping_add(1)),
            Ok(false) => self.stop(),
            Err(e) => {
                self.stop();
                self.fail(&e);
            }
        }
    }
    /// Shows a mistake of the game where nobody can miss it.
    pub fn fail(self, error: &str) {
        crate::log::say(crate::log::Level::ERROR, "editor", error.into());
        self.log_round.set(crate::log::round());
        self.layout.show(Pane::Console);
        self.tell("The game stopped with an error. The console says why.");
    }
}

//! The material that is open, and everything that the parts of the panel share.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::SystemTime;

use ae_editor::astra::canvas::{Camera, Selection};
use ae_editor::astra::nodegraph;
use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::astra::{Point, Rect};
use ae_editor::{Desk, Opened, Preview, Saved};
use ae_gem_material_client::{
    Compiled, Contents, Graph, Library, Look, Materials, Mistake, Value, compile,
};
use astra_engine_client::prelude::{Mut, Scene, Vec3, World};

use crate::cards::Choice;
use crate::edit::{self, Order};
use crate::{ENDING, USED, cards, tried};

/// The endings of files of models.
pub const MODELS: &[&str] = &["glb", "gltf"];
/// Where new files go.
const FOLDER: &str = "materials";
/// Where nodes go that become a file.
const PARTS: &str = "nodes";
/// So many files can be based on each other.
const DEEP: usize = 8;
/// So many older versions are searched for what is pasted.
const KEPT: usize = 256;

/// After so many pictures of the preview, files with WGSL are looked at again, as other programs
/// change them.
const LOOKED: u32 = 60;

/// When files were changed. The name "" is there after gems have come.
type Seen = HashMap<String, Option<SystemTime>>;

/// A material as the file of a panel.
#[derive(Clone, PartialEq)]
pub struct Doc(pub Contents);

impl Default for Doc {
    fn default() -> Self {
        Self(Contents::Graph(Graph::default()))
    }
}

impl Saved for Doc {
    fn text(&self) -> String {
        self.0.to_json().trim_end().to_owned()
    }
    fn read(text: &str) -> Result<Self, String> {
        let read = Contents::from_json(text);
        read.map(Self).map_err(|mistake| mistake.to_string())
    }
}

/// What a file with other values is based on.
#[derive(Clone, Debug, Default)]
pub struct Base {
    pub graph: Graph,
    /// The values that it has without its own.
    pub values: BTreeMap<String, Value>,
    /// Why there is no graph.
    pub trouble: Option<String>,
}

/// Copies are the same.
#[derive(Clone, Copy)]
pub struct Work {
    pub desk: Desk,
    pub open: Opened<Doc>,
    pub preview: Signal<Preview>,
    /// What the preview shows: a form, or the file of a model.
    pub shape: Signal<String>,
    /// The graph as cards.
    pub cards: Signal<Rc<nodegraph::Graph>>,
    pub camera: Signal<Option<Camera>>,
    /// Where the graph is seen.
    pub view: Signal<Option<(Rect, Camera)>>,
    pub chosen: Signal<Selection>,
    pub made: Signal<Rc<Result<Compiled, Mistake>>>,
    pub base: Signal<Rc<Base>>,
    /// Everything that the graph can use: the files of the project, and what gems have.
    pub library: Signal<Rc<Library>>,
    /// What can be added to the graph.
    pub choices: Signal<Rc<Vec<Choice>>>,
    /// What gems have, as soon as the preview is there.
    given: Signal<Option<Rc<Library>>>,
    seen: Signal<Rc<RefCell<Seen>>>,
    steps: Signal<u32>,
    /// Whether things behind it are seen, so that the preview needs some.
    clear: Signal<bool>,
    /// Older graphs, for what is pasted: the clipboard has only cards.
    before: Signal<Rc<RefCell<Vec<Graph>>>>,
    /// The node that the preview shows alone.
    pub alone: Signal<Option<u64>>,
}

impl Work {
    pub fn new(desk: Desk) -> Self {
        let work = Self {
            desk,
            open: Opened::new(desk),
            preview: signal(tried::preview(desk)),
            shape: signal(tried::FORMS[0].to_owned()),
            cards: signal(cards::empty()),
            camera: signal(None),
            view: signal(None),
            chosen: signal(Selection::new()),
            made: signal(Rc::new(compile(&Graph::default()))),
            base: signal(Rc::default()),
            library: signal(Rc::default()),
            choices: signal(Rc::new(cards::choices(&Library::default()))),
            given: signal(None),
            seen: signal(Rc::default()),
            steps: signal(0),
            clear: signal(false),
            before: signal(Rc::default()),
            alone: signal(None),
        };
        effect(move || {
            let files = work.desk.files(USED);
            let given = work.given.get();
            untrack(|| work.read_files(&files, given.as_deref()));
        });
        // Whatever has changed the file, everything follows.
        effect(move || {
            let doc = work.open.get();
            let _ = work.library.get();
            untrack(|| work.follow(&doc.0));
        });
        work
    }

    /// Reads the files that have changed.
    fn read_files(self, files: &[String], given: Option<&Library>) {
        let seen = self.seen.get_untracked();
        let mut seen = seen.borrow_mut();
        // From the beginning if files are gone, or gems have come.
        let is_same = given.is_none_or(|_| seen.contains_key("")) && {
            let known = seen.keys().filter(|name| !name.is_empty());
            known.into_iter().all(|name| files.contains(name))
        };
        let mut library = if is_same {
            (*self.library.get_untracked()).clone()
        } else {
            seen.clear();
            given.cloned().unwrap_or_default()
        };
        let mut is_new = !is_same;
        if given.is_some() {
            seen.insert(String::new(), None);
        }
        let folder = self.desk.folder();
        for file in files {
            let path = folder.join(file);
            let now = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if seen.get(file) != Some(&now)
                && let Ok(text) = std::fs::read_to_string(path)
            {
                library.put(file, &text);
                seen.insert(file.clone(), now);
                is_new = true;
            }
        }
        if is_new {
            let choices = cards::choices(&library);
            batch(|| {
                if *self.choices.get_untracked() != choices {
                    self.choices.set(Rc::new(choices));
                }
                self.library.set(Rc::new(library));
            });
        }
    }

    /// After each picture of the preview.
    pub fn go_on(self, preview: &Preview) {
        let steps = self.steps.get_untracked().wrapping_add(1);
        self.steps.set(steps);
        if steps.is_multiple_of(LOOKED) {
            let files = untrack(|| self.desk.files(USED));
            self.read_files(&files, self.given.get_untracked().as_deref());
        }
        if self.given.get_untracked().is_some() {
            return;
        }
        // Which nodes the gems of the project bring along.
        let ask = |world: &mut World| {
            let mut library = world.get_resource::<Materials>()?.library().clone();
            library.clear();
            Some(library)
        };
        if let Some(Some(library)) = preview.world(ask) {
            self.given.set(Some(Rc::new(library)));
        }
    }

    fn follow(self, contents: &Contents) {
        let library = self.library.get_untracked();
        let base = match contents {
            Contents::Graph(_) => Base::default(),
            Contents::Look(look) => self.base_of(look),
        };
        let graph = match contents {
            Contents::Graph(graph) => graph,
            Contents::Look(_) => &base.graph,
        };
        let made = library.compile(graph);
        let is_there =
            |id: &u64| graph.node(*id).is_some() || graph.notes.iter().any(|note| note.id == *id);
        let chosen = self.chosen.get_untracked();
        let left: Selection = chosen.iter().copied().filter(is_there).collect();
        let cards = Rc::new(cards::of(graph, &library));
        if matches!(contents, Contents::Graph(_)) {
            let before = self.before.get_untracked();
            let mut before = before.borrow_mut();
            // Pulling at a value is not worth a version of its own.
            let has_same_nodes = |old: &Graph| {
                let place = |n: &ae_gem_material_client::Node| (n.id, n.at);
                old.notes == graph.notes
                    && old
                        .nodes
                        .iter()
                        .map(place)
                        .eq(graph.nodes.iter().map(place))
            };
            if before.last().is_some_and(has_same_nodes) {
                before.pop();
            }
            before.push(graph.clone());
            let old = before.len().saturating_sub(KEPT);
            before.drain(..old);
        }
        batch(|| {
            self.chosen.set_if_changed(left);
            self.cards.set(cards);
            self.made.set(Rc::new(made));
            self.base.set(Rc::new(base));
        });
        if let Ok(made) = self.made.get_untracked().as_ref()
            && self.clear.get_untracked() != made.see_through
        {
            self.clear.set(made.see_through);
            self.show();
        }
        self.send();
    }

    /// Follows the files that a look is based on, down to the graph.
    fn base_of(self, look: &Look) -> Base {
        let mut base = Base::default();
        let mut from = look.from.clone();
        for _ in 0..DEEP {
            let text = std::fs::read_to_string(self.desk.folder().join(&from));
            let read = text.map_err(|error| error.to_string());
            let read = read.and_then(|t| Contents::from_json(&t).map_err(|m| m.to_string()));
            match read {
                Ok(Contents::Look(look)) => {
                    for (name, value) in look.values {
                        base.values.entry(name).or_insert(value);
                    }
                    from = look.from;
                }
                Ok(Contents::Graph(graph)) => {
                    if let Err(mistake) = self.library.get_untracked().compile(&graph) {
                        base.trouble = Some(format!("{from}: {mistake}"));
                    }
                    base.graph = graph;
                    return base;
                }
                Err(error) => {
                    base.trouble = Some(format!("{from}: {error}"));
                    return base;
                }
            }
        }
        base.trouble = Some("It is based on itself, or on too many others".into());
        base
    }

    /// Another file was opened.
    pub fn begin(self) {
        batch(|| {
            self.chosen.set(Selection::new());
            self.camera.set(None);
            self.alone.set(None);
        });
        self.show();
    }

    pub fn show_shape(self, shape: String) {
        self.shape.set(shape);
        self.show();
    }

    fn show(self) {
        let path = untrack(|| self.open.path());
        let shape = self.shape.get_untracked();
        let scene = tried::scene(&shape, path.as_deref(), self.clear.get_untracked());
        let preview = self.preview.get_untracked();
        preview.show(scene);
        let is_model = !tried::FORMS.contains(&shape.as_str());
        // How large a model is, is not known here. This suits one of a person.
        let half = if is_model { 0.9 } else { 0.42 };
        let middle = if is_model { Vec3::Y * 0.9 } else { Vec3::ZERO };
        let eye = ae_editor::Eye::framing([middle - half, middle + half]);
        let now = untrack(|| preview.eye());
        preview.set_eye(ae_editor::Eye {
            yaw: now.yaw,
            pitch: now.pitch,
            ..eye
        });
    }

    /// Shows what is not in the file yet, in the preview and in the game that runs.
    fn send(self) {
        let Some(path) = untrack(|| self.open.path()) else {
            return;
        };
        let doc = untrack(|| self.open.get());
        let change = |world: &mut World, contents: &Contents| {
            if world.contains_resource::<Materials>() && world.contains_resource::<Scene>() {
                world.resource_scope(|world, mut materials: Mut<Materials>| {
                    let mut scene = world.resource_mut::<Scene>();
                    materials.change(&mut scene, &path, contents);
                });
            }
        };
        // The game never shows a node alone.
        let alone = self.alone.get_untracked().and_then(|id| match &doc.0 {
            Contents::Graph(graph) => edit::only(graph, &self.library.get_untracked(), id),
            Contents::Look(_) => None,
        });
        if alone.is_none() {
            self.alone.set_if_changed(None);
        }
        let shown = alone.map(Contents::Graph);
        let preview = self.preview.get_untracked();
        preview.world(|world| change(world, shown.as_ref().unwrap_or(&doc.0)));
        self.desk.game(|world| change(world, &doc.0));
    }

    /// Lets the preview show only what comes out of the node that is chosen, or everything again.
    pub fn show_alone(self) {
        let chosen = self.chosen.get_untracked();
        let id = match (self.alone.get_untracked(), chosen.first()) {
            (None, Some(id)) if chosen.len() == 1 => Some(*id),
            (None, _) => {
                self.desk
                    .tell("Select the node that the preview should show.");
                return;
            }
            _ => None,
        };
        self.alone.set(id);
        self.send();
        if id.is_some() && self.alone.get_untracked().is_none() {
            self.desk.tell("Nothing comes out of this node.");
        }
    }

    /// Makes a file of its own out of what is chosen, and uses it here.
    pub fn take_out(self) {
        if !untrack(|| self.is_graph()) {
            self.desk
                .tell("This material only has other values. Its nodes are in another file.");
            return;
        }
        let library = self.library.get_untracked();
        let chosen = self.chosen.get_untracked();
        // The frame that they are in often says what they do.
        let mut graph = untrack(|| self.with_graph(Clone::clone));
        let group = graph.groups.iter().find(|group| {
            let mut all = group.nodes.iter();
            !group.name.is_empty() && all.all(|id| chosen.contains(id))
        });
        let name: String = group.map_or("part", |group| &group.name).to_lowercase();
        let name: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let files = untrack(|| self.desk.files(USED));
        let path = |i: usize| match i {
            1 => format!("{PARTS}/{name}.{}", ENDING[0]),
            i => format!("{PARTS}/{name}-{i}.{}", ENDING[0]),
        };
        let free = (1..).map(path).find(|path| !files.contains(path));
        let file = free.unwrap_or_default();
        let (part, id) = match edit::take_out(&mut graph, &library, &chosen, &file) {
            Ok(made) => made,
            Err(why) => return self.desk.tell(why),
        };
        let text = Doc(Contents::Graph(part)).text() + "\n";
        if let Err(why) = self.desk.write(&file, &text) {
            return self
                .desk
                .tell(format!("{file} could not be written: {why}"));
        }
        let files = untrack(|| self.desk.files(USED));
        self.read_files(&files, self.given.get_untracked().as_deref());
        self.edit("", |old| *old = graph);
        self.chosen.set([id].into());
        self.desk.tell(format!("The nodes are in {file} now."));
    }

    /// Puts what is chosen in order, or everything if nothing or only one is.
    pub fn put_in_order(self, order: Order) {
        let chosen = self.chosen.get_untracked();
        let cards = self.cards.get_untracked();
        let ids = untrack(|| self.with_graph(|g| g.nodes.iter().map(|n| n.id).collect::<Vec<_>>()));
        let all = ids
            .into_iter()
            .filter(|id| chosen.len() < 2 || chosen.contains(id))
            .filter_map(|id| {
                let r = cards.node(id)?.rect;
                Some((id, [r.x(), r.y(), r.width(), r.height()]))
            })
            .collect();
        self.edit("", |g| {
            let places = edit::ordered(g, &all, order);
            edit::put(g, &places);
        });
    }

    /// Goes to a card and chooses it.
    pub fn go_to(self, id: u64) {
        let cards = self.cards.get_untracked();
        let Some(card) = cards.node(id) else { return };
        let zoom = self.view.get_untracked().map_or(1.0, |(_, now)| now.zoom());
        let camera = Camera::new(card.rect.center(), zoom.max(0.8));
        batch(|| {
            self.chosen.set([id].into());
            self.camera.set(Some(camera));
        });
    }

    /// What stands in the way of drawing it. It is followed.
    pub fn trouble(self) -> Option<String> {
        if let Some(trouble) = self.base.with(|base| base.trouble.clone()) {
            return Some(trouble);
        }
        let made = self.made.get();
        let mistake = made.as_ref().as_ref().err()?;
        let name = mistake.node.and_then(|id| {
            let cards = self.cards.get();
            cards.node(id).map(|card| card.title.clone())
        });
        Some(match name {
            Some(name) => format!("{name}: {}", mistake.text),
            None => {
                let mut text = mistake.text.lines().next().unwrap_or_default().to_owned();
                if let Some(first) = text.get(..1).map(str::to_uppercase) {
                    text.replace_range(..1, &first);
                }
                text
            }
        })
    }

    /// The node that a mistake is about. It is followed.
    pub fn wrong(self) -> Option<u64> {
        self.made.with(|made| made.as_ref().as_ref().err()?.node)
    }

    /// Whether the nodes can be changed, and not only values. It is followed.
    pub fn is_graph(self) -> bool {
        self.open.with(|doc| matches!(doc.0, Contents::Graph(_)))
    }

    /// Changes the graph. Nothing happens if the file only has values.
    pub fn edit(self, key: &str, change: impl FnOnce(&mut Graph)) {
        self.open.edit(key, |doc| {
            if let Contents::Graph(graph) = &mut doc.0 {
                change(graph);
            }
        });
    }

    /// Older versions of the graph and of those that were open, the newest one last.
    pub fn older(self) -> Rc<RefCell<Vec<Graph>>> {
        self.before.get_untracked()
    }

    /// The place in the middle of what is seen of the graph.
    pub fn middle(self) -> Point {
        let view = self.view.get_untracked();
        view.map_or(Point::new(0.0, 0.0), |(_, camera)| camera.center)
    }

    /// A new graph: a colour and how rough it is, as every material has them.
    pub fn create(self) {
        let mut graph = Graph::default();
        let surface = graph.add("surface");
        let color = graph.add("own-color");
        graph.set(color, "name", "Colour".into());
        graph.set(color, "value", [0.6, 0.6, 0.6].into());
        let rough = graph.add("own-number");
        graph.set(rough, "name", "Roughness".into());
        graph.set(rough, "value", 0.6.into());
        graph.link((color, "out"), (surface, "color"));
        graph.link((rough, "out"), (surface, "roughness"));
        for (id, at) in [
            (surface, [320.0, 0.0]),
            (color, [0.0, 0.0]),
            (rough, [0.0, 144.0]),
        ] {
            if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == id) {
                node.at = at;
            }
        }
        let doc = Doc(Contents::Graph(graph));
        self.open.create(FOLDER, "material", ENDING[0], &doc);
    }

    /// A new file with the same nodes as another one.
    pub fn create_from(self, file: &str) {
        let look = Look {
            from: file.to_owned(),
            values: BTreeMap::new(),
        };
        let name = file.rsplit('/').next().unwrap_or(file);
        let name = name.split('.').next().unwrap_or(name);
        let folder = file.rsplit_once('/').map_or(FOLDER, |(folder, _)| folder);
        let doc = Doc(Contents::Look(look));
        self.open.create(folder, name, ENDING[0], &doc);
    }
}

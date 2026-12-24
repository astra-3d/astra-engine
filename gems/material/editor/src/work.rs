//! The material that is open, and everything that the parts of the panel share.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ae_editor::astra::canvas::{Camera, Selection};
use ae_editor::astra::nodegraph;
use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::astra::{Point, Rect};
use ae_editor::{Desk, Opened, Preview, Saved};
use ae_gem_material_client::{Compiled, Contents, Graph, Look, Materials, Mistake, Value, compile};
use astra_engine_client::prelude::{Mut, Scene, Vec3, World};

use crate::{ENDING, cards, tried};

/// The endings of files of models.
pub const MODELS: &[&str] = &["glb", "gltf"];
/// Where new files go.
const FOLDER: &str = "materials";
/// So many files can be based on each other.
const DEEP: usize = 8;
/// So many older versions are searched for what is pasted.
const KEPT: usize = 256;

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
    /// Whether things behind it are seen, so that the preview needs some.
    clear: Signal<bool>,
    /// Older graphs, for what is pasted: the clipboard has only cards.
    before: Signal<Rc<RefCell<Vec<Graph>>>>,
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
            clear: signal(false),
            before: signal(Rc::default()),
        };
        // Whatever has changed the file, everything follows.
        effect(move || {
            let doc = work.open.get();
            untrack(|| work.follow(&doc.0));
        });
        work
    }

    fn follow(self, contents: &Contents) {
        let base = match contents {
            Contents::Graph(_) => Base::default(),
            Contents::Look(look) => self.base_of(look),
        };
        let graph = match contents {
            Contents::Graph(graph) => graph,
            Contents::Look(_) => &base.graph,
        };
        let made = compile(graph);
        let is_there =
            |id: &u64| graph.node(*id).is_some() || graph.notes.iter().any(|note| note.id == *id);
        let chosen = self.chosen.get_untracked();
        let left: Selection = chosen.iter().copied().filter(is_there).collect();
        let cards = Rc::new(cards::of(graph));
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
                    if let Err(mistake) = compile(&graph) {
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
        let change = |world: &mut World| {
            if world.contains_resource::<Materials>() && world.contains_resource::<Scene>() {
                world.resource_scope(|world, mut materials: Mut<Materials>| {
                    let mut scene = world.resource_mut::<Scene>();
                    materials.change(&mut scene, &path, &doc.0);
                });
            }
        };
        self.preview.get_untracked().world(change);
        self.desk.game(change);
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

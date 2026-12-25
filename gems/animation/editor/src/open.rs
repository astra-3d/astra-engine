//! The graph that is open, and everything that the parts of the panel share.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::{Desk, Preview};
use ae_gem_animation::{
    Auto, Does, Figure, Graph, GraphValue, Layer, Machine, Motions, Much, State, change_graph,
};
use astra_engine_client::prelude::{Entity, World};
use astra_engine_client::scene::{ObjectId, Value};

use crate::place::Place;
use crate::wires::{Arrow, Cards};
use crate::{edit, tried};

/// The endings of files of graphs.
pub const ENDING: &[&str] = &["agraph"];
/// The endings of files of models.
pub const MODELS: &[&str] = &["glb", "gltf"];
/// Changes of the same thing that come faster than this are one step to undo.
const TOGETHER: Duration = Duration::from_millis(900);
/// Steps that can be undone.
const STEPS: usize = 200;

/// Files, and when they were changed.
type Stamps = Vec<(String, Option<SystemTime>)>;

/// What runs at the moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// The state of each layer, with those that it is inside of: `Air/Land`.
    pub states: Vec<String>,
    /// How much of the movement of each layer is done.
    pub parts: Vec<f32>,
    /// What each layer mixes: the movement, how much of it is done, and how much it counts.
    pub mixes: Vec<Vec<(String, f32, f32)>>,
    /// How many seconds each layer has been in its state.
    pub stays: Vec<f32>,
    /// The movement that is seen most, and how much of it is done.
    pub motion: Option<(String, f32)>,
    /// It is a character of the game, and not the one in the preview.
    pub is_game: bool,
    /// The values of the graph.
    pub values: BTreeMap<String, f32>,
}

/// The graph that is open. Copies are the same one.
#[derive(Clone, Copy)]
pub struct Open {
    pub desk: Desk,
    pub preview: Signal<Preview>,
    /// Its file in the project.
    pub path: Signal<Option<String>>,
    pub graph: Signal<Rc<Graph>>,
    pub cards: Signal<Rc<Cards>>,
    pub undo: Signal<Vec<Rc<Graph>>>,
    pub redo: Signal<Vec<Rc<Graph>>>,
    /// What was changed last, and when.
    last: Signal<Option<(String, Instant)>>,
    /// The text of the file, as it was read or written last.
    written: Signal<String>,
    /// The layer and the states in it that are shown.
    pub place: Signal<Place>,
    /// The cards that are selected.
    pub chosen: Signal<BTreeSet<u64>>,
    /// The arrow that is selected, if no card is.
    pub arrow: Signal<Option<Arrow>>,
    /// States that were copied.
    pub copied: Signal<Option<Rc<Machine>>>,
    /// The movement that is shown alone, instead of the graph.
    pub motion: Signal<Option<String>>,
    /// The moment that is selected.
    pub moment: Signal<Option<usize>>,
    /// The model of the preview, and its movements.
    pub model: Signal<Option<String>>,
    pub motions: Signal<Option<Arc<Motions>>>,
    stamps: Signal<Stamps>,
    /// What stands in the way of playing it.
    pub trouble: Signal<Option<String>>,
    pub live: Signal<Live>,
    /// The values that are tried in the preview.
    pub tries: Signal<BTreeMap<String, f32>>,
    /// Metres per second, and degrees per second.
    pub speed: Signal<f64>,
    pub turn: Signal<f64>,
}

impl Open {
    pub fn new(desk: Desk) -> Self {
        let open = Self {
            desk,
            preview: signal(tried::preview(desk)),
            path: signal(None),
            graph: signal(Rc::default()),
            cards: signal(Rc::default()),
            undo: signal(Vec::new()),
            redo: signal(Vec::new()),
            last: signal(None),
            written: signal(String::new()),
            place: signal(Place::default()),
            chosen: signal(BTreeSet::new()),
            arrow: signal(None),
            copied: signal(None),
            motion: signal(None),
            moment: signal(None),
            model: signal(None),
            motions: signal(None),
            stamps: signal(Vec::new()),
            trouble: signal(None),
            live: signal(Live::default()),
            tries: signal(BTreeMap::new()),
            speed: signal(0.0),
            turn: signal(0.0),
        };
        effect(move || {
            let place = open.place.get();
            let cards = open.graph.with(|g| place.of(g).map(Cards::new));
            open.cards.set(Rc::new(cards.unwrap_or_default()));
        });
        // What runs in the game, once for each of its frames.
        effect(move || {
            let _ = open.desk.frames();
            if open.desk.is_playing() {
                untrack(|| open.watch_game());
            }
        });
        // Another movement, or the graph again.
        effect(move || {
            let _ = open.motion.get();
            untrack(|| open.send());
        });
        open
    }

    /// Reads the file that the panel is to show, if it is another one.
    pub fn follow_desk(self) {
        let path = untrack(|| self.desk.file());
        if path != self.path.get_untracked() {
            self.save();
            self.load(path);
        }
    }

    fn load(self, path: Option<String>) {
        let full = path.as_ref().map(|p| self.desk.folder().join(p));
        let text = full.map(std::fs::read_to_string);
        let read = match text {
            None => Ok((String::new(), Graph::default())),
            Some(Err(e)) => Err(e.to_string()),
            Some(Ok(text)) => Graph::from_text(&text)
                .map_err(|e| e.to_string())
                .map(|graph| (text, graph)),
        };
        let (text, graph) = match read {
            Ok(it) => it,
            Err(e) => {
                let name = path.as_deref().unwrap_or_default();
                self.desk.complain(format!("{name}: {e}"));
                self.desk.tell(format!("{name} cannot be opened"));
                // It must not be written over.
                self.desk.open(None);
                return self.load(None);
            }
        };
        batch(|| {
            self.path.set(path);
            self.graph.set(Rc::new(graph));
            self.written.set(text);
            self.undo.set(Vec::new());
            self.redo.set(Vec::new());
            self.last.set(None);
            self.place.set(Place::default());
            self.chosen.set(BTreeSet::new());
            self.arrow.set(None);
            self.moment.set(None);
            self.motion.set(None);
            self.tries.set(BTreeMap::new());
            self.live.set(Live::default());
        });
        let model = self.path.get_untracked().and_then(|p| self.model_for(&p));
        self.show_model(model);
    }

    /// Reads the file again if something else has changed it.
    pub fn look_again(self) {
        let Some(path) = self.path.get_untracked() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(self.desk.folder().join(&path)) else {
            return;
        };
        if self.written.with(|w| *w == text) {
            return;
        }
        // Somebody may be in the middle of writing it.
        let Ok(graph) = Graph::from_text(&text) else {
            return;
        };
        self.written.set(text);
        self.put(graph, None);
        self.desk
            .tell(format!("{path} was changed elsewhere and read again"));
    }

    /// Whether there is something that is not in the file yet.
    pub fn is_changed(self) -> bool {
        self.path.with(Option::is_some) && {
            let text = self.graph.with(|g| g.to_text());
            let saved = self
                .written
                .with(|w| Graph::from_text(w).map(|g| g.to_text()));
            saved.ok().is_none_or(|s| s != text)
        }
    }

    /// Whether nothing has been changed for a moment.
    pub fn is_calm(self) -> bool {
        let last = self.last.get_untracked();
        last.is_none_or(|(_, when)| when.elapsed() > Duration::from_millis(300))
    }

    /// Writes the file, if something is not there yet.
    pub fn save(self) {
        let Some(path) = self
            .path
            .get_untracked()
            .filter(|_| untrack(|| self.is_changed()))
        else {
            return;
        };
        let text = self.graph.with(|g| g.to_text()) + "\n";
        match self.desk.write(&path, &text) {
            Ok(()) => self.written.set(text),
            Err(e) => {
                self.desk.tell(format!("{path} could not be written"));
                self.desk.complain(format!("{path}: {e}"));
                // Not again and again.
                self.written.set(text);
            }
        }
    }

    /// A new graph beside the others.
    pub fn create(self) {
        let files = untrack(|| self.desk.files(ENDING));
        let name = edit::free_name("character", |n| {
            files.contains(&format!("graphs/{n}.agraph"))
        });
        let path = format!("graphs/{name}.agraph");
        let first = State {
            name: "Stand".into(),
            ..State::default()
        };
        let layer = Layer {
            machine: Machine {
                states: vec![first],
                ..Machine::default()
            },
            ..Layer::default()
        };
        let graph = Graph {
            layers: vec![layer],
            ..Graph::default()
        };
        match self.desk.write(&path, &(graph.to_text() + "\n")) {
            Ok(()) => self.desk.open(Some(&path)),
            Err(e) => self.desk.tell(format!("{path} could not be written: {e}")),
        }
    }

    /// Changes the graph. Changes with the same key that follow each other are one step.
    pub fn edit(self, key: &str, change: impl FnOnce(&mut Graph)) {
        let mut graph = (*self.graph.get_untracked()).clone();
        change(&mut graph);
        self.put(graph, Some(key).filter(|k| !k.is_empty()));
    }

    /// Changes the states that are shown.
    pub fn edit_here(self, key: &str, change: impl FnOnce(&mut Machine)) {
        let place = self.place.get_untracked();
        self.edit(key, |g| {
            if let Some(machine) = place.of_mut(g) {
                change(machine);
            }
        });
    }

    /// Shows the states of another place.
    pub fn go_to(self, place: Place) {
        batch(|| {
            self.arrow.set_if_changed(None);
            self.chosen.set_if_changed(BTreeSet::new());
            self.motion.set_if_changed(None);
            self.place.set_if_changed(place);
        });
    }

    /// Shows the states around those that are shown, with that one selected in which they are.
    pub fn go_out(self) -> bool {
        let Some((place, state)) = self.place.get_untracked().out() else {
            return false;
        };
        self.go_to(place);
        self.choose([state]);
        true
    }

    fn put(self, graph: Graph, key: Option<&str>) {
        let old = self.graph.get_untracked();
        if self.path.get_untracked().is_none() || *old == graph {
            return;
        }
        let now = Instant::now();
        let last = self.last.get_untracked();
        let goes_on = last.is_some_and(|(k, when)| Some(&*k) == key && now - when < TOGETHER);
        batch(|| {
            if !goes_on {
                self.undo.update(|u| {
                    u.push(old);
                    if u.len() > STEPS {
                        u.remove(0);
                    }
                });
            }
            self.redo.update(Vec::clear);
            self.last.set(Some((key.unwrap_or_default().into(), now)));
            self.show(Rc::new(graph));
        });
        self.send();
    }

    fn show(self, graph: Rc<Graph>) {
        let before = self.place.get_untracked();
        let place = before.nearest(&graph);
        let states = place.of(&graph).map_or(0, |m| m.states.len());
        self.place.set_if_changed(place);
        let mut chosen = self.chosen.get_untracked();
        if place != before {
            chosen.clear();
        }
        let left = chosen.iter().copied().filter(|c| *c <= states as u64);
        self.chosen.set_if_changed(left.collect());
        let moment = self.moment.get_untracked();
        self.moment
            .set_if_changed(moment.filter(|m| *m < graph.events.len()));
        self.graph.set(graph);
        // The cards follow the graph at once.
        let arrow = self.arrow.get_untracked();
        let is_there = |a: &Arrow| self.cards.with(|c| c.arrows.iter().any(|(b, _)| a == b));
        self.arrow.set_if_changed(arrow.filter(is_there));
    }

    /// Selects states.
    pub fn choose(self, states: impl IntoIterator<Item = usize>) {
        batch(|| {
            self.arrow.set_if_changed(None);
            self.chosen
                .set(states.into_iter().map(crate::wires::card).collect());
        });
    }

    /// One step back, or forwards again.
    pub fn step(self, is_back: bool) {
        let (from, to) = if is_back {
            (self.undo, self.redo)
        } else {
            (self.redo, self.undo)
        };
        let next = Cell::new(None);
        if from.with(Vec::is_empty) {
            return;
        }
        batch(|| {
            from.update(|all| next.set(all.pop()));
            if let Some(graph) = next.take() {
                to.update(|all| all.push(self.graph.get_untracked()));
                self.last.set(Some((String::new(), Instant::now())));
                self.show(graph);
            }
        });
        self.send();
    }

    /// Gives the graph to the preview and to the game that runs.
    pub fn send(self) {
        let Some(path) = self.path.get_untracked() else {
            return;
        };
        let graph = self.graph.get_untracked();
        let motions = self.motions.get_untracked();
        let trouble = motions
            .and_then(|m| graph.plan(m).err())
            .map(|e| e.to_string());
        let shown = match self.motion.get_untracked() {
            Some(motion) => alone(&motion),
            None => (*graph).clone(),
        };
        let preview = self.preview.get_untracked();
        // What cannot be played is said by `trouble`, and the last one that can goes on.
        preview.world(|world| _ = change_graph(world, &path, &shown));
        self.desk
            .game(|world| _ = change_graph(world, &path, &graph));
        self.trouble.set_if_changed(trouble);
    }

    /// The model of the first object that does what the graph says, or the first one that moves.
    fn model_for(self, path: &str) -> Option<String> {
        let text =
            |desk: Desk, id: ObjectId, part: &str, key: &str| match desk.setting(id, part, key) {
                Some(Value::Text(text)) => Some(text),
                _ => None,
            };
        untrack(|| {
            let uses =
                |desk: Desk, id| text(desk, id, "animation", "graph").as_deref() == Some(path);
            let user = self.desk.find(uses);
            let model = user.and_then(|id| text(self.desk, id, "shape", "model"));
            // Otherwise the first one that can do all of it.
            let models = self.models();
            let graph = self.graph.get_untracked();
            let fits = |model: &&String| {
                let motions = Motions::read(self.desk.folder().join(model));
                motions.is_ok_and(|m| graph.plan(Arc::new(m)).is_ok())
            };
            model.or_else(|| {
                let found = models.iter().find(fits).cloned();
                found.or_else(|| models.into_iter().next())
            })
        })
    }

    /// The models of the project that can move.
    pub fn models(self) -> Vec<String> {
        let folder = self.desk.folder();
        let mut files = self.desk.files(MODELS);
        files.retain(|f| tried::can_move(&folder.join(f)));
        files
    }

    /// The files with movements of others that a model has in the scene.
    fn more_for(self, model: &str) -> Vec<String> {
        let lent = |desk: Desk, id: ObjectId| {
            let is = desk.setting(id, "shape", "model");
            if !matches!(is, Some(Value::Text(is)) if is == model) {
                return None;
            }
            let Some(Value::List { list }) = desk.setting(id, "animation", "more") else {
                return None;
            };
            let files = list.into_iter().filter_map(|value| match value {
                Value::Text(file) if !file.is_empty() => Some(file),
                _ => None,
            });
            Some(files.collect::<Vec<_>>()).filter(|files| !files.is_empty())
        };
        untrack(|| {
            let id = self.desk.find(|desk, id| lent(desk, id).is_some());
            id.and_then(|id| lent(self.desk, id)).unwrap_or_default()
        })
    }

    /// Shows another model in the preview.
    pub fn show_model(self, model: Option<String>) {
        let folder = self.desk.folder();
        let more = model.as_ref().map(|m| self.more_for(m)).unwrap_or_default();
        let motions = model.as_ref().and_then(|m| {
            let read = Motions::read(folder.join(m));
            let read = read.map_err(|e| self.desk.complain(format!("{m}: {e}")));
            let mut read = read.ok()?;
            for (file, e) in read.add_files(&folder, &more) {
                self.desk.complain(format!("{file}: {e}"));
            }
            Some(Arc::new(read))
        });
        let path = self.path.get_untracked();
        batch(|| {
            self.stamps.set(self.stamps_of(model.as_deref(), &more));
            self.model.set(model.clone());
            self.motions.set(motions);
        });
        let scene = tried::scene(model.as_deref(), &more, path.as_deref());
        self.preview.get_untracked().show(scene);
        self.send();
    }

    /// The files with movements that are shown, and when they were changed.
    fn stamps_of(self, model: Option<&str>, more: &[String]) -> Stamps {
        let folder = self.desk.folder();
        let all = model.into_iter().chain(more.iter().map(String::as_str));
        let at = |file: &str| std::fs::metadata(folder.join(file)).ok()?.modified().ok();
        all.map(|file| (file.to_owned(), at(file))).collect()
    }

    /// Reads the movements again if one of their files has changed, or if there are others.
    pub fn look_at_motions(self) {
        let Some(model) = self.model.get_untracked() else {
            return;
        };
        let now = self.stamps_of(Some(&model), &self.more_for(&model));
        if now != self.stamps.get_untracked() {
            self.show_model(Some(model));
        }
    }

    /// Called after each step of the preview.
    pub fn watch_preview(self, preview: &Preview) {
        let (tries, motion) = (self.tries.get_untracked(), self.motion.get_untracked());
        let is_alone = motion.is_some();
        let (speed, turn) = (self.speed.get_untracked(), self.turn.get_untracked());
        let place = preview
            .world(|world| tried::drive(world, if is_alone { [0.0; 2] } else { [speed, turn] }));
        if let Some(Some(place)) = place {
            preview.look_at(place);
        }
        // A new world has read the file, which may be older, and does not know what is shown.
        let is_new = preview.world(tried::is_new).unwrap_or(false);
        if is_new {
            self.send();
        }
        let live = preview.world(|world| {
            let entity = tried::character(world)?;
            let mut figure = world.get_mut::<Figure>(entity)?;
            for (name, value) in &tries {
                figure.set(name, *value);
            }
            Some(live(world, entity, false))
        });
        let is_game = untrack(|| self.game_object()).is_some();
        if let Some(Some(live)) = live
            && (is_alone || !is_game)
        {
            self.set_live(live);
        }
    }

    /// The object of the game that does what the graph says, the selected one first.
    fn game_object(self) -> Option<ObjectId> {
        let path = self.path.get()?;
        if !self.desk.is_playing() {
            return None;
        }
        let uses = |desk: Desk, id| {
            let graph = desk.setting(id, "animation", "graph");
            matches!(graph, Some(Value::Text(graph)) if graph == path)
        };
        let selected = self.desk.selected().filter(|id| uses(self.desk, *id));
        selected.or_else(|| self.desk.find(uses))
    }

    fn watch_game(self) {
        let object = self.game_object();
        if self.motion.get_untracked().is_some() {
            return;
        }
        let live = object.and_then(|id| {
            let live = self.desk.playing(id, |world, entity| {
                world.get::<Figure>(entity)?;
                Some(live(world, entity, true))
            });
            live.flatten()
        });
        if let Some(live) = live {
            self.set_live(live);
        }
    }

    /// Lets a value be fired in the preview.
    pub fn fire(self, name: &str) {
        self.preview.get_untracked().world(|world| {
            let entity = tried::character(world)?;
            Some(world.get_mut::<Figure>(entity)?.fire(name))
        });
    }

    /// Shows a place in a movement, and lets it stand still there.
    pub fn seek(self, motion: &str, part: f32) {
        if self.motion.with(|m| m.as_deref() != Some(motion)) {
            self.motion.set(Some(motion.into()));
        }
        let preview = self.preview.get_untracked();
        preview.run(false);
        preview.world(|world| {
            let entity = tried::character(world)?;
            let mut figure = world.get_mut::<Figure>(entity)?;
            figure.set(GOES, 0.0);
            figure.seek(0, part.clamp(0.0, 0.9999));
            Some(())
        });
        // Two ticks, as what is seen lies between the last two.
        preview.advance(Duration::from_millis(17));
        preview.advance(Duration::from_millis(17));
        preview.world(|world| {
            let entity = tried::character(world)?;
            Some(world.get_mut::<Figure>(entity)?.set(GOES, 1.0))
        });
        self.watch_preview(&preview);
    }

    /// Takes over what runs. The timeline has the movement of the layer that is shown, if it does
    /// something.
    fn set_live(self, mut live: Live) {
        let layer = self.place.get_untracked().layer;
        let own = live.mixes.get(layer).and_then(|all| {
            let most = all.iter().max_by(|a, b| a.2.total_cmp(&b.2))?;
            Some((most.0.clone(), most.1))
        });
        live.motion = own.or(live.motion);
        self.live.set_if_changed(live);
    }

    /// The movement on the timeline: the one that is shown alone, or the one that is seen.
    pub fn on_timeline(self) -> Option<String> {
        let own = self.motion.get();
        own.or_else(|| self.live.with(|l| l.motion.as_ref().map(|m| m.0.clone())))
    }

    /// The names of all values, those that are always there first.
    pub fn values(self) -> Vec<String> {
        let auto = Auto::ALL.iter().map(|a| a.name().to_owned());
        self.graph.with(|g| {
            auto.chain(g.values.iter().map(|v| v.name.clone()))
                .collect()
        })
    }

    /// The names of all movements of the model.
    pub fn motion_names(self) -> Vec<String> {
        self.motions.with(|m| {
            let all = m.iter().flat_map(|m| &m.all);
            all.map(|m| m.name.clone()).collect()
        })
    }
}

/// The value that lets a movement on the timeline go on.
const GOES: &str = "goes";

/// A graph that shows one movement.
fn alone(motion: &str) -> Graph {
    let state = State {
        name: motion.into(),
        does: Does::Motion(motion.into()),
        speed: Much::Value(GOES.into()),
        ..State::default()
    };
    Graph {
        values: vec![GraphValue {
            name: GOES.into(),
            first: 1.0,
        }],
        layers: vec![Layer {
            machine: Machine {
                states: vec![state],
                ..Machine::default()
            },
            ..Layer::default()
        }],
        ..Graph::default()
    }
}

fn live(world: &World, entity: Entity, is_game: bool) -> Live {
    let Some(figure) = world.get::<Figure>(entity) else {
        return Live::default();
    };
    let motions = figure.plan().motions();
    let names = figure.plan().value_names();
    let states = (0..).map_while(|layer| figure.state(layer));
    let states: Vec<String> = states.map(str::to_owned).collect();
    let layers = 0..states.len();
    let mixes = layers.clone().map(|layer| {
        let all = figure.mixes(layer);
        all.map(|(m, part, share)| (motions.all[m].name.clone(), part, share))
            .collect()
    });
    Live {
        parts: layers.clone().filter_map(|l| figure.part(l)).collect(),
        stays: layers.filter_map(|l| figure.stays(l)).collect(),
        mixes: mixes.collect(),
        states,
        motion: figure
            .motion()
            .map(|(m, part)| (motions.all[m].name.clone(), part)),
        is_game,
        values: names
            .filter_map(|n| Some((n.to_owned(), figure.get(n)?)))
            .collect(),
    }
}

//! The graph as cards and wires, and what is done with them.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ae_editor::astra::canvas::Selection;
use ae_editor::astra::nodegraph::{
    Comment, Edit, Fragment, Graph as Cards, GraphEditor, Group as Frame, Link as Wire,
    Node as Card, NodeType, Port, Route, Socket, Status,
};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::style::{GraphStyle, Styles, Theme};
use ae_editor::astra::ui::{Element, EventCx};
use ae_editor::astra::widgets::{Dropdown, Dynamic, MenuEntry};
use ae_editor::astra::{Color, Point, Rect, Size, Vec2};
use ae_editor::kit::{self, hex};
use ae_gem_material_client::{
    Contents, Form, Graph, Holds, Library, NODES, Node, Note, Port as Own, Role, Value, node_kind,
};

use crate::edit;
use crate::work::Work;

/// How large a new note is.
const NOTE: Size = Size::new(208.0, 64.0);
/// How far a copy is from what it was made of.
const ASIDE: Vec2 = Vec2::new(32.0, 32.0);
/// The names of what goes through wires, for their colours.
const NUMBERS: &str = "numbers";
const TEXTURE: &str = "texture";
const LOOK: &str = "look";

/// The kind of what goes through a port, for Astra.
fn sort(holds: Holds) -> &'static str {
    match holds {
        Holds::Texture => TEXTURE,
        Holds::Look => LOOK,
        Holds::Wide(_) | Holds::Fit => NUMBERS,
    }
}

fn ports(form: &Form) -> (Vec<Port>, Vec<Port>) {
    let port = |port: &Own| Port::named(sort(port.holds), port.name.clone());
    let inputs = form.inputs.iter().map(port).collect();
    (inputs, form.outputs.iter().map(port).collect())
}

/// Something that can be added.
#[derive(Clone, PartialEq)]
pub struct Choice {
    kind: &'static str,
    /// For a node that is in another file.
    file: Option<String>,
    form: Form,
}

/// Every kind of node, and then the files of the project and of gems.
pub fn choices(library: &Library) -> Vec<Choice> {
    let kinds = NODES.iter().map(|kind| Choice {
        kind: kind.key,
        file: None,
        form: kind.into(),
    });
    let files = library.names().filter_map(|file| {
        let form = library.form_of(file)?;
        let kind = if form.role == Role::Code {
            "code"
        } else {
            "part"
        };
        let file = Some(file.to_owned());
        // A graph without a result is of no use to others.
        (!form.outputs.is_empty()).then_some(Choice { kind, file, form })
    });
    let mut files: Vec<_> = files.collect();
    files.sort_by(|a, b| (&a.form.group, &a.form.name).cmp(&(&b.form.group, &b.form.name)));
    kinds.chain(files).collect()
}

/// The colour of a group of nodes, or of what goes through a wire.
fn color(name: &str) -> Option<Color> {
    Some(match name {
        NUMBERS => hex(0x9FB4BC),
        TEXTURE => hex(0xE0A040),
        LOOK => hex(0xC4607A),
        "Result" => hex(0x8C3A48),
        "Layers" | "Materials" => hex(0x7A3E58),
        "Own parts" => hex(0x4E6A33),
        "Other files" | "Own WGSL" => hex(0x5D5A3A),
        "Values" => hex(0x2C6E55),
        "Textures" => hex(0x80591F),
        "Known" => hex(0x35638F),
        "Bumps" => hex(0x6A4A2C),
        "Movement" => hex(0x3C7060),
        "Coordinates" => hex(0x2A6C7C),
        "Numbers" => hex(0x47555C),
        "Directions" => hex(0x55529A),
        "Patterns" => hex(0x74407F),
        "Colours" => hex(0x8A5A2E),
        "Choices" => hex(0x5F6B2E),
        _ => return None,
    })
}

thread_local! {
    static STYLE: GraphStyle = style();
}

/// The cards of Astra's look for editors, in the colours of this one. There is nothing to fold and
/// no icon, so the names get that room.
fn style() -> GraphStyle {
    let mut style = GraphStyle::resolve(&Styles::new(Theme::editor_dark()));
    style.surface = kit::CARD;
    style.hover = kit::CARD;
    style.accent = kit::EDGE;
    if let Some(cards) = &mut style.split {
        cards.block = (2.0, Color::TRANSPARENT);
        cards.icons[1] = 0.0;
        cards.states[0] = kit::WRONG;
        // The names of ports matter more than calm, as the surface has many of them.
        cards.detail = cards.detail.map(|zoom| zoom.min(0.5));
    }
    style
}

fn size(title: &str, inputs: &[Port], outputs: &[Port], has_picture: bool) -> Size {
    let names = |ports: &[Port]| -> Vec<String> { ports.iter().map(|p| p.label.clone()).collect() };
    let (inputs, outputs) = (names(inputs), names(outputs));
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let outputs: Vec<&str> = outputs.iter().map(String::as_str).collect();
    STYLE.with(|style| {
        let cards = style.split.as_ref();
        cards.map_or(Size::new(160.0, 80.0), |cards| {
            cards.size(title.chars().count(), &inputs, &outputs, has_picture)
        })
    })
}

/// What a card says: its own name or number if it has one.
pub fn title(node: &Node, form: Option<&Form>) -> String {
    let Some(kind) = node_kind(&node.kind) else {
        return format!("{}?", node.kind);
    };
    match (kind.role, node.values.get("value"), form) {
        (Role::Parameter | Role::Taken | Role::Given, ..) => {
            edit::name_of(node).unwrap_or(kind.name).to_owned()
        }
        (Role::Fixed, Some(Value::Number(number)), _) => format!("{number}"),
        (Role::Part | Role::Code, _, None) => match node.values.get("file") {
            Some(Value::Text(file)) => format!("{file}?"),
            _ => kind.name.to_owned(),
        },
        (_, _, Some(form)) => form.name.clone(),
        _ => kind.name.to_owned(),
    }
}

fn is_color(node: &Node) -> bool {
    matches!(node.kind.as_str(), "color" | "own-color")
}

/// No cards.
pub fn empty() -> Rc<Cards> {
    Rc::new(Cards::new(Vec::new(), Vec::new()).expect("nothing can be wrong in it"))
}

/// The cards and wires of a graph. What makes no sense in it is left out: the compiler tells.
pub fn of(graph: &Graph, library: &Library) -> Cards {
    let mut known = BTreeSet::new();
    let nodes = graph.nodes.iter().filter(|n| known.insert(n.id));
    let nodes: Vec<Card> = nodes
        .map(|node| {
            let form = library.form(node);
            let (inputs, outputs) = form.as_ref().map(ports).unwrap_or_default();
            let title = title(node, form.as_ref());
            let size = size(&title, &inputs, &outputs, is_color(node));
            Card {
                id: node.id,
                rect: Rect::from_xywh(node.at[0], node.at[1], size.width, size.height),
                title,
                category: form.map_or(String::new(), |form| form.group),
                inputs,
                outputs,
                folded: !is_color(node),
            }
        })
        .collect();
    let mut taken = BTreeSet::new();
    let mut routes = Vec::new();
    let mut links = Vec::new();
    for link in &graph.links {
        let Some(wire) = wire(graph, library, link) else {
            continue;
        };
        if taken.insert((wire.to.node, wire.to.port)) {
            links.push(wire);
            let points = link.via.iter().map(|p| Point::new(p[0], p[1])).collect();
            routes.push(Route { link: wire, points });
        }
    }
    let mut framed = BTreeSet::new();
    let frames = graph.groups.iter().filter_map(|group| {
        let own = group.nodes.iter().copied();
        let members: Selection = own
            .filter(|id| known.contains(id) && framed.insert(*id))
            .collect();
        (!members.is_empty()).then(|| Frame {
            title: group.name.clone(),
            members,
        })
    });
    let frames = frames.collect();
    let notes = graph.notes.iter().filter(|note| known.insert(note.id));
    let notes = notes.map(|note| Comment {
        id: note.id,
        text: note.text.clone(),
        rect: {
            let [width, high] = note.size.map(|v| v.max(16.0));
            Rect::from_xywh(note.at[0], note.at[1], width, high)
        },
    });
    let cards = Cards::annotated(nodes, links, frames, notes.collect());
    // Only places that are no numbers are left to be wrong.
    let cards = cards.or_else(|_| Cards::new(Vec::new(), Vec::new()));
    cards.expect("nothing can be wrong in it").routed(routes)
}

/// A link as a wire, if both ends are there and fit.
fn wire(graph: &Graph, library: &Library, link: &ae_gem_material_client::Link) -> Option<Wire> {
    let form = |id| library.form(graph.node(id)?);
    let (from, to) = (form(link.from.0)?, form(link.to.0)?);
    let output = from.outputs.iter().position(|o| o.key == link.from.1)?;
    let input = to.inputs.iter().position(|i| i.key == link.to.1)?;
    if sort(from.outputs[output].holds) != sort(to.inputs[input].holds) {
        return None;
    }
    let socket = |node, port| Socket { node, port };
    Some(Wire {
        from: socket(link.from.0, output),
        to: socket(link.to.0, input),
    })
}

/// The keys of the ports at the ends of a wire.
fn keys(graph: &Graph, library: &Library, wire: Wire) -> Option<(String, String)> {
    let form = |id| library.form(graph.node(id)?);
    let from = form(wire.from.node)?
        .outputs
        .get(wire.from.port)?
        .key
        .clone();
    let to = form(wire.to.node)?.inputs.get(wire.to.port)?.key.clone();
    Some((from, to))
}

fn connect(graph: &mut Graph, library: &Library, wire: Wire) {
    if let Some((from, to)) = keys(graph, library, wire) {
        graph.link((wire.from.node, &from), (wire.to.node, &to));
    }
}

fn types(choices: &[Choice]) -> Vec<NodeType> {
    let types = choices.iter().map(|choice| {
        let (inputs, outputs) = ports(&choice.form);
        NodeType {
            category: choice.form.group.clone(),
            title: choice.form.name.clone(),
            inputs,
            outputs,
        }
    });
    types.collect()
}

/// The graph. It is made again when there is something else to add to it; where one looks and what
/// is chosen stays.
pub fn cards(work: Work) -> Element {
    let choices = move || work.choices.get();
    Dynamic::new(choices, move |choices| editor(work, choices)).into()
}

fn editor(work: Work, choices: &[Choice]) -> Element {
    let swatch = move |list: &mut ae_editor::astra::render::DisplayList, card: &Card, r: Rect| {
        if let Some(color) = untrack(|| work.color(card.id)) {
            list.fill_rounded_rect(r, 2.0, color);
        }
    };
    let editor = GraphEditor::new(work.cards, work.camera, work.chosen, swatch, move |edit| {
        act(work, edit);
    });
    editor
        .style(|_| STYLE.with(Clone::clone))
        .colors(color)
        .status(move |card| (work.wrong() == Some(card.id)).then_some(Status::Failed))
        .view(work.view)
        .without_dialogs()
        .node_types(types(choices))
        .custom_picker(move |cx, found| {
            let at = cx.pointer().unwrap_or(cx.rect().center());
            let anchor = Rect::from_xywh(at.x, at.y, 1.0, 1.0);
            pick(cx, work, found, Some(anchor));
        })
        .into()
}

/// The nodes and notes of the graph, by name: the number, what it says, and what it is.
pub fn list(work: Work) -> Vec<(u64, String, String)> {
    let library = work.library.get();
    let mut all: Vec<_> = work.with_graph(|graph| {
        let nodes = graph.nodes.iter().map(|node| {
            let form = library.form(node);
            let title = title(node, form.as_ref());
            let kind = form.map_or(String::new(), |form| form.name);
            let kind = if kind == title { String::new() } else { kind };
            (node.id, title, kind)
        });
        let notes = graph.notes.iter();
        let notes = notes.map(|note| (note.id, note.text.clone(), "Note".to_owned()));
        nodes.chain(notes).collect()
    });
    all.sort_by_key(|(id, title, _)| (title.to_lowercase(), *id));
    all
}

/// Every kind of node, to be added there.
pub fn all(work: Work, at: Point) -> Vec<(usize, Edit)> {
    let count = work.choices.get_untracked().len();
    let all = (0..count).map(|kind| (kind, Edit::Add(kind, at)));
    all.collect()
}

/// A menu of nodes, below what was clicked or at a place of the window.
pub fn pick(cx: &mut EventCx<'_>, work: Work, found: Vec<(usize, Edit)>, at: Option<Rect>) {
    let has_surface = untrack(|| work.with_graph(|g| g.nodes.iter().any(|n| n.kind == "surface")));
    let choices = work.choices.get_untracked();
    let own = untrack(|| work.open.path());
    let mut group = "";
    let mut entries = Vec::new();
    for (index, edit) in found {
        let Some(choice) = choices.get(index) else {
            continue;
        };
        // Neither a second result nor the graph inside of itself.
        if has_surface && choice.kind == "surface" || choice.file.is_some() && choice.file == own {
            continue;
        }
        if choice.form.group != group {
            group = &choice.form.group;
            entries.push(MenuEntry::heading(group));
        }
        let add = move |_: &mut EventCx<'_>| act(work, edit.clone());
        let about = match &choice.file {
            Some(file) if choice.form.about.is_empty() => file.clone(),
            _ => choice.form.about.clone(),
        };
        entries.push(MenuEntry::item(choice.form.name.clone(), None, add).detail(about));
    }
    let menu = Dropdown::new(entries).width(340.0);
    let menu = menu.searchable("Search nodes", "There is no such node.");
    match at {
        Some(at) => menu.open_at(cx, at),
        None => menu.open(cx),
    }
}

/// Does to the file what was done to the cards.
pub fn act(work: Work, edit: Edit) {
    match edit {
        Edit::Undo => return work.open.step(true),
        Edit::Redo => return work.open.step(false),
        Edit::Fold(_) => return,
        _ => {}
    }
    if !untrack(|| work.is_graph()) {
        work.desk.tell(
            "This material only has other values. Its nodes are in the file that it is made from.",
        );
        return;
    }
    let library = work.library.get_untracked();
    let choices = work.choices.get_untracked();
    let library = &*library;
    let mut chosen = None;
    match edit {
        Edit::Move(ids, by) => work.edit("", |g| edit::shift(g, &ids, [by.x, by.y])),
        Edit::Connect(wire) => work.edit("", |g| connect(g, library, wire)),
        Edit::Disconnect(wire) => work.edit("", |g| {
            if let Some((_, to)) = keys(g, library, wire) {
                let is_it =
                    |end: &ae_gem_material_client::End| end.0 == wire.to.node && end.1 == to;
                g.links.retain(|link| !is_it(&link.to));
            }
        }),
        Edit::Route(route) => work.edit("", |g| {
            let Some((_, to)) = keys(g, library, route.link) else {
                return;
            };
            let id = route.link.to.node;
            let mut links = g.links.iter_mut();
            if let Some(link) = links.find(|l| l.to.0 == id && l.to.1 == to) {
                link.via = route.points.iter().map(|p| [p.x, p.y]).collect();
            }
        }),
        Edit::Delete(ids) => work.edit("", |g| edit::remove(g, &ids)),
        Edit::Duplicate(ids) => work.edit("", |g| {
            let from = g.clone();
            chosen = Some(edit::copy(g, &from, &ids, [ASIDE.x, ASIDE.y]));
        }),
        Edit::Paste(fragment, at) => chosen = paste(work, &fragment, at),
        Edit::Add(kind, at) => work.edit("", |g| {
            chosen = choices.get(kind).map(|kind| [add(g, kind, at)].into());
        }),
        Edit::AddConnected {
            kind,
            at,
            socket,
            input,
            port,
        } => work.edit("", |g| {
            let Some(kind) = choices.get(kind) else {
                return;
            };
            let node = add(g, kind, at);
            let own = Socket { node, port };
            let (from, to) = if input { (own, socket) } else { (socket, own) };
            connect(g, library, Wire { from, to });
            chosen = Some([node].into());
        }),
        Edit::Group(ids, name) => {
            let name = if name.is_empty() { "Group" } else { &name };
            work.edit("", |g| edit::group(g, &ids, name));
        }
        Edit::Ungroup(ids) => work.edit("", |g| edit::ungroup(g, &ids)),
        Edit::Comment(at, text) => work.edit("", |g| {
            let id = g.free();
            g.notes.push(Note {
                id,
                at: [at.x - NOTE.width / 2.0, at.y - NOTE.height / 2.0],
                size: [NOTE.width, NOTE.height],
                text: if text.is_empty() { "Note".into() } else { text },
            });
            chosen = Some([id].into());
        }),
        Edit::SetComment(id, text) => work.edit("", |g| {
            if let Some(note) = g.notes.iter_mut().find(|n| n.id == id) {
                note.text = text;
            }
        }),
        Edit::Fold(_) | Edit::Undo | Edit::Redo => {}
    }
    if let Some(chosen) = chosen {
        work.chosen.set(chosen);
    }
}

/// Adds a node with its middle there.
fn add(graph: &mut Graph, choice: &Choice, at: Point) -> u64 {
    let (inputs, outputs) = ports(&choice.form);
    let has_picture = matches!(choice.kind, "color" | "own-color");
    let size = size(&choice.form.name, &inputs, &outputs, has_picture);
    let at = [at.x - size.width / 2.0, at.y - size.height / 2.0];
    let id = edit::add(graph, choice.kind, at.map(f32::round));
    if let Some(file) = &choice.file {
        graph.set(id, "file", Value::Text(file.clone()));
    }
    id
}

/// The clipboard has only cards. What they were is in the older graphs.
fn paste(work: Work, fragment: &Fragment, at: Point) -> Option<Selection> {
    let library = work.library.get_untracked();
    let older = work.older();
    let older = older.borrow();
    let was = |graph: &&Graph| {
        let node = |card: &Card| {
            let node = graph.node(card.id);
            node.is_some_and(|n| {
                let title = title(n, library.form(n).as_ref());
                n.at == [card.rect.x(), card.rect.y()] && title == card.title
            })
        };
        let note = |own: &Comment| {
            graph
                .notes
                .iter()
                .any(|n| n.id == own.id && n.text == own.text)
        };
        fragment.nodes.iter().all(node) && fragment.comments.iter().all(note)
    };
    let Some(from) = older.iter().rev().find(was) else {
        work.desk
            .tell("What was copied is not from a material that was open here.");
        return None;
    };
    let nodes = fragment.nodes.iter().map(|n| (n.id, n.rect));
    let all: BTreeMap<u64, Rect> = nodes
        .chain(fragment.comments.iter().map(|c| (c.id, c.rect)))
        .collect();
    let bounds = all.values().copied().reduce(Rect::union)?;
    let by = at - bounds.center();
    let ids = all.into_keys().collect();
    let mut new = None;
    work.edit("", |g| {
        new = Some(edit::copy(g, from, &ids, [by.x.round(), by.y.round()]));
    });
    new
}

impl Work {
    /// Asks something about the graph, also if it is the one of another file. It is followed.
    pub fn with_graph<R>(self, ask: impl FnOnce(&Graph) -> R) -> R {
        self.open.with(|doc| match &doc.0 {
            Contents::Graph(graph) => ask(graph),
            Contents::Look(_) => self.base.with(|base| ask(&base.graph)),
        })
    }

    /// The colour that a node has in this material.
    fn color(self, id: u64) -> Option<Color> {
        let (name, value) = self.with_graph(|g| {
            let node = g.node(id).filter(|n| is_color(n))?;
            Some((
                edit::name_of(node)?.to_owned(),
                node.values.get("value").cloned(),
            ))
            .or_else(|| Some((String::new(), node.values.get("value").cloned())))
        })?;
        let value = self.own_value(&name).or(value);
        Some(crate::side::shown(crate::side::numbers(
            value.as_ref(),
            3,
            &[1.0],
        )))
    }

    /// What this file, or one that it is made from, says for a value of the graph.
    pub fn own_value(self, name: &str) -> Option<Value> {
        self.open.with(|doc| match &doc.0 {
            Contents::Graph(_) => None,
            Contents::Look(look) => {
                let own = look.values.get(name).cloned();
                own.or_else(|| self.base.with(|base| base.values.get(name).cloned()))
            }
        })
    }
}

//! The values of what is chosen, or everything that a material can set.

use std::rc::Rc;

use ae_editor::astra::Color;
use ae_editor::astra::reactive::{Signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, ScrollArea};
use ae_editor::kit::{self, icons, named, row, title};
use ae_gem_material_client::{
    Contents, Form, Holds, Look, Node, Preset, REACH, Role, Value, node_kind,
};
use astra_engine_client::scene::linear;

use crate::edit;
use crate::work::{Base, Doc, Work};
use crate::{ENDING, cards};

/// The endings of files of pictures.
const PICTURES: &[&str] = &["png", "jpg", "jpeg"];
/// The largest number of a field.
const FAR: f64 = 100_000.0;
/// The width of a button beside a field, in pixels.
const BUTTON: f32 = -26.0;

type Rows = Vec<Element>;

/// So many numbers out of a value: one stands for all of them.
pub fn numbers(value: Option<&Value>, wide: usize, default: &[f32]) -> Vec<f32> {
    let all = match value {
        Some(Value::Number(number)) => std::slice::from_ref(number),
        Some(Value::Numbers(all)) => all,
        _ => default,
    };
    let last = all.last().copied().unwrap_or(0.0);
    (0..wide)
        .map(|i| all.get(i).copied().unwrap_or(last))
        .collect()
}

/// Linear light as a colour of the window.
pub fn shown(light: Vec<f32>) -> Color {
    let part = |i: usize| {
        let v = light.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    Color::rgba(part(0), part(1), part(2), 1.0)
}

/// What decides which rows there are. Values are not in it: fields follow those themselves.
#[derive(Clone, PartialEq)]
struct Shape {
    path: Option<String>,
    is_graph: bool,
    chosen: Vec<u64>,
    /// Links of what is chosen, or the names of what can be set.
    parts: Vec<String>,
}

pub fn side(work: Work) -> Element {
    let shape = move || {
        let is_graph = work.is_graph();
        let chosen: Vec<u64> = if is_graph {
            work.chosen.with(|all| all.iter().copied().collect())
        } else {
            Vec::new()
        };
        let parts = match chosen[..] {
            [] => parameters(work)
                .into_iter()
                .map(|own| format!("{} {} {:?}", own.name, own.node, own.sort))
                .collect(),
            _ => work.with_graph(|g| {
                let own = |id| chosen.contains(&id);
                let links = g.links.iter().filter(|l| own(l.to.0));
                let links = links.map(|l| l.to.1.clone());
                let groups = g.groups.iter().enumerate();
                let groups = groups.filter(|(_, group)| group.nodes.iter().any(|id| own(*id)));
                links
                    .chain(groups.map(|(i, _)| format!("in {i}")))
                    .chain(chosen.iter().filter_map(|id| {
                        // Its file and what comes from outside decide about the rows.
                        let node = g.node(*id)?;
                        let form = work.library.with(|library| library.form(node))?;
                        let is_other = [Role::Part, Role::Code, Role::Taken].contains(&form.role);
                        is_other.then(|| format!("{:?} {form:?}", node.values.get("file")))
                    }))
                    .chain(chosen.iter().filter_map(|id| {
                        let is_clear = g.node(*id)?.values.contains_key("see-through");
                        is_clear.then(|| "see-through".to_owned())
                    }))
                    .chain(chosen.iter().flat_map(|id| {
                        let node = g.node(*id);
                        let used = EXTRAS.iter().filter(move |(main, _)| {
                            node.is_some_and(|node| node.values.get(*main).is_some_and(is_more))
                        });
                        used.map(|(main, _)| format!("with {main}"))
                    }))
                    .collect()
            }),
        };
        Shape {
            path: work.open.path(),
            is_graph,
            chosen,
            parts,
        }
    };
    let made = Dynamic::new(shape, move |shape| {
        let mut rows = Vec::new();
        if shape.path.is_some() {
            untrack(|| match shape.chosen[..] {
                [] => values(work, shape.is_graph, &mut rows),
                [id] => one(work, id, &mut rows),
                _ => several(work, shape.chosen.len(), &mut rows),
            });
        }
        Flex::column().with(rows)
    });
    ScrollArea::new().with(made)
}

/// What a material of this graph can set: its name, node, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Number,
    Color,
    Texture,
}

/// Something that the material can set.
#[derive(Clone, Debug)]
struct Own {
    name: String,
    node: u64,
    sort: Sort,
    preset: Option<Value>,
}

/// Read from the nodes, so that a mistake somewhere does not take the fields away. Textures of
/// graphs that are inside of it come from the finished one.
fn parameters(work: Work) -> Vec<Own> {
    let mut all: Vec<Own> = Vec::new();
    work.with_graph(|graph| {
        for node in &graph.nodes {
            let sort = match node.kind.as_str() {
                "own-number" => Sort::Number,
                "own-color" => Sort::Color,
                "own-texture" => Sort::Texture,
                _ => continue,
            };
            let name = edit::name_of(node).unwrap_or_default();
            if !all.iter().any(|known| known.name == name) {
                all.push(Own {
                    name: name.to_owned(),
                    node: node.id,
                    sort,
                    preset: node.values.get("value").cloned(),
                });
            }
        }
    });
    all.sort_by_key(|own| own.node);
    if !work.is_graph() {
        work.made.with(|made| {
            let made = made.as_ref().as_ref().map(|made| &*made.parameters);
            for own in made.unwrap_or_default() {
                if let Preset::Texture { file, .. } = &own.default
                    && !all.iter().any(|known| known.name == own.name)
                {
                    all.push(Own {
                        name: own.name.clone(),
                        node: own.node,
                        sort: Sort::Texture,
                        preset: Some(Value::Text(file.clone())),
                    });
                }
            }
        });
    }
    all
}

/// The value of a node, or of a file with other values.
#[derive(Clone)]
enum Spot {
    Node(u64, Rc<str>),
    /// With what the file is made from, the name, and what the graph has.
    Own(Signal<Rc<Base>>, String, Option<Value>),
}

impl Spot {
    fn node(id: u64, key: &str) -> Self {
        Self::Node(id, key.into())
    }

    fn read(&self, doc: &Doc) -> Option<Value> {
        match (self, &doc.0) {
            (Self::Node(id, key), Contents::Graph(graph)) => {
                graph.node(*id)?.values.get(&**key).cloned()
            }
            (Self::Own(base, name, preset), Contents::Look(look)) => {
                let own = look.values.get(name).cloned();
                own.or_else(|| {
                    base.with(|base| {
                        let value = base.values.get(name).cloned();
                        value.or_else(|| preset.clone())
                    })
                })
            }
            _ => None,
        }
    }

    fn write(&self, doc: &mut Doc, value: Option<Value>) {
        match (self, &mut doc.0) {
            (Self::Node(id, key), Contents::Graph(graph)) => edit::set(graph, *id, key, value),
            (Self::Own(_, name, _), Contents::Look(Look { values, .. })) => {
                match value {
                    Some(value) => values.insert(name.clone(), value),
                    None => values.remove(name),
                };
            }
            _ => {}
        }
    }
}

/// Fields for so many numbers beside each other.
fn fields(
    work: Work,
    name: &str,
    spot: &Spot,
    wide: usize,
    default: &[f32],
) -> Vec<(f32, Element)> {
    let field = |i: usize| {
        let name = match wide {
            1 => name.to_owned(),
            _ => format!("{name} {}", ["X", "Y", "Z", "W"][i.min(3)]),
        };
        let (from, to) = (spot.clone(), spot.clone());
        let (one, other) = (default.to_vec(), default.to_vec());
        let field = work.open.number(
            name,
            [-FAR, FAR],
            "",
            move |d| numbers(from.read(d).as_ref(), wide, &one).get(i).copied(),
            move |d, new| {
                let mut all = numbers(to.read(d).as_ref(), wide, &other);
                all[i] = new;
                let value = match all[..] {
                    [one] => Value::Number(one),
                    _ => Value::Numbers(all),
                };
                to.write(d, Some(value));
            },
        );
        Some((1.0, field?))
    };
    (0..wide).filter_map(field).collect()
}

fn color(work: Work, name: &str, spot: &Spot, default: &[f32]) -> Element {
    let (from, to) = (spot.clone(), spot.clone());
    let default = default.to_vec();
    let now = move || {
        let value = work.open.with(|d| from.read(d));
        shown(numbers(value.as_ref(), 3, &default))
    };
    let key = name.to_owned();
    let put = move |c: Color| {
        let light = linear([c.r, c.g, c.b].map(|v| v.clamp(0.0, 1.0)));
        // Without digits that nobody sees.
        let light = light.map(|v| (v * 10_000.0).round() / 10_000.0);
        let value = Value::Numbers(light.into());
        work.open.edit(&key, |d| to.write(d, Some(value)));
    };
    kit::color_field(name, now, put, move || swatches(work), || {})
}

/// The colours of the graph and of this file.
fn swatches(work: Work) -> Vec<Color> {
    let mut found: Vec<Color> = Vec::new();
    for own in parameters(work) {
        if own.sort != Sort::Color {
            continue;
        }
        let value = work.own_value(&own.name).or(own.preset);
        let color = shown(numbers(value.as_ref(), 3, &[1.0]));
        if !found.contains(&color) {
            found.push(color);
        }
    }
    found
}

fn picture(work: Work, spot: &Spot) -> Option<Element> {
    let mut files = work.desk.files(PICTURES);
    files.insert(0, String::new());
    let (from, to) = (spot.clone(), spot.clone());
    work.open.one_of(
        "Picture",
        files,
        "White",
        move |d| match from.read(d) {
            Some(Value::Text(file)) => Some(file),
            _ => Some(String::new()),
        },
        move |d, file| to.write(d, (!file.is_empty()).then_some(Value::Text(file))),
    )
}

/// Everything that the material can set.
fn values(work: Work, is_graph: bool, rows: &mut Rows) {
    rows.push(title("Values", []));
    if !is_graph {
        let own = work.open.path();
        let files = work.desk.files(ENDING).into_iter();
        let files = files.filter(|f| Some(f) != own.as_ref()).collect();
        let from = work.open.one_of(
            "Made from",
            files,
            "Nothing",
            |d| match &d.0 {
                Contents::Look(look) => Some(look.from.clone()),
                Contents::Graph(_) => None,
            },
            |d, file| {
                if let Contents::Look(look) = &mut d.0 {
                    look.from = file;
                }
            },
        );
        rows.extend(named("Made from", from));
    }
    for own in parameters(work) {
        let (name, sort) = (own.name, own.sort);
        let spot = if is_graph {
            Spot::node(own.node, "value")
        } else {
            Spot::Own(work.base, name.clone(), own.preset)
        };
        let mut field = match sort {
            Sort::Number => fields(work, &name, &spot, 1, &[0.0]),
            Sort::Color => vec![(1.0, color(work, &name, &spot, &[1.0]))],
            Sort::Texture => picture(work, &spot).map(|p| (1.0, p)).into_iter().collect(),
        };
        if !is_graph {
            let back = kit::button(icons::RESET, "As it is in the other file", move |_| {
                work.open.edit("", |d| spot.write(d, None));
            });
            field.push((BUTTON, back));
        }
        rows.push(row(name, field));
    }
}

fn buttons(work: Work) -> [Element; 2] {
    use ae_editor::astra::nodegraph::Edit;
    let copy = kit::button(icons::DUPLICATE, "Duplicate it", move |_| {
        cards::act(work, Edit::Duplicate(work.chosen.get_untracked()));
    });
    let remove = kit::button(icons::TRASH, "Remove it", move |_| {
        cards::act(work, Edit::Delete(work.chosen.get_untracked()));
    });
    [copy, remove]
}

fn several(work: Work, count: usize, rows: &mut Rows) {
    rows.push(title(format!("{count} nodes"), buttons(work)));
    group(work, rows);
}

/// The name of the group that what is chosen is in.
fn group(work: Work, rows: &mut Rows) {
    let index = work.chosen.with(|all| {
        work.with_graph(|g| {
            let mut groups = g.groups.iter();
            groups.position(|group| group.nodes.iter().any(|id| all.contains(id)))
        })
    });
    let Some(index) = index else { return };
    let name = work.open.line(
        "Name of the group",
        move |d| match &d.0 {
            Contents::Graph(g) => Some(g.groups.get(index)?.name.clone()),
            Contents::Look(_) => None,
        },
        move |d, name| {
            if let Contents::Graph(g) = &mut d.0 {
                g.groups[index].name = name;
            }
        },
    );
    rows.extend(named("Group", name));
}

fn one(work: Work, id: u64, rows: &mut Rows) {
    let node = work.with_graph(|g| g.node(id).cloned());
    let Some(node) = node else {
        note(work, id, rows);
        return;
    };
    let form = work.library.with(|library| library.form(&node));
    let name = form.as_ref().map(|form| form.name.clone());
    let name = name.unwrap_or("A node that is not known".into());
    rows.push(title(name, buttons(work)));
    if matches!(node.kind.as_str(), "part" | "code") {
        file(work, &node, rows);
    }
    if let Some(form) = form {
        own(work, &node, &form, rows);
        inputs(work, id, &form, rows);
    }
    group(work, rows);
}

fn note(work: Work, id: u64, rows: &mut Rows) {
    rows.push(title("Note", buttons(work)));
    let text = work.open.line(
        "Text of the note",
        move |d| match &d.0 {
            Contents::Graph(g) => Some(g.notes.iter().find(|n| n.id == id)?.text.clone()),
            Contents::Look(_) => None,
        },
        move |d, text| {
            if let Contents::Graph(g) = &mut d.0
                && let Some(note) = g.notes.iter_mut().find(|n| n.id == id)
            {
                note.text = text;
            }
        },
    );
    rows.extend(named("Text", text));
}

/// The name and the value of a node that has them.
fn own(work: Work, node: &Node, kind: &Form, rows: &mut Rows) {
    let id = node.id;
    if matches!(kind.role, Role::Parameter | Role::Taken | Role::Given) {
        let spot = Spot::node(id, "name");
        let from = spot.clone();
        let name = work.open.line(
            "Name of the value",
            move |d| match from.read(d) {
                Some(Value::Text(name)) => Some(name),
                _ => Some(String::new()),
            },
            move |d, name| spot.write(d, Some(Value::Text(name))),
        );
        rows.extend(named("Name", name));
    }
    if matches!(node.kind.as_str(), "paint" | "land") {
        // What the graph calls each of them, for brushes.
        let plain = node_kind(&node.kind).map_or(&[][..], |kind| kind.outputs);
        for output in plain {
            let spot = Spot::node(id, output.key);
            let from = spot.clone();
            let name = work.open.line(
                format!("Name of \"{}\"", output.name),
                move |d| match from.read(d) {
                    Some(Value::Text(name)) => Some(name),
                    _ => Some(String::new()),
                },
                move |d, name| {
                    let name = (!name.trim().is_empty()).then_some(Value::Text(name));
                    spot.write(d, name);
                },
            );
            rows.extend(named(output.name, name));
        }
        return;
    }
    if !matches!(kind.role, Role::Parameter | Role::Fixed | Role::Taken) {
        return;
    }
    let value = Spot::node(id, "value");
    let holds = kind.outputs.first().map_or(Holds::Fit, |o| o.holds);
    match holds {
        Holds::Texture => {
            rows.extend(named("Picture", picture(work, &value)));
            let holds = Spot::node(id, "holds");
            let from = holds.clone();
            let data = work.open.switch(
                "It holds numbers and no colours",
                move |d| Some(from.read(d) == Some(Value::Text("numbers".into()))),
                move |d, on| holds.write(d, on.then(|| Value::Text("numbers".into()))),
            );
            rows.extend(named("Numbers", data));
        }
        _ if node.kind.ends_with("color") => {
            let default: &[f32] = if kind.role == Role::Fixed {
                &[0.0]
            } else {
                &[1.0]
            };
            rows.push(row(
                "Colour",
                vec![(1.0, color(work, "Colour", &value, default))],
            ));
        }
        Holds::Wide(wide) => {
            let fields = fields(work, "Value", &value, wide.into(), &[0.0]);
            rows.push(row("Value", fields));
            if kind.role == Role::Taken {
                rows.extend(named("How many", width(work, id)));
            }
        }
        Holds::Fit | Holds::Look => {}
    }
}

/// How many numbers a graph gets there from outside.
fn width(work: Work, id: u64) -> Option<Element> {
    let spot = Spot::node(id, "value");
    let from = spot.clone();
    work.open.one_of(
        "How many numbers",
        ["1", "2", "3", "4"].map(String::from).into(),
        "1",
        move |d| match from.read(d) {
            Some(Value::Numbers(all)) => Some(all.len().to_string()),
            _ => Some("1".into()),
        },
        move |d, count| {
            let count = count.parse().unwrap_or(1);
            let all = numbers(spot.read(d).as_ref(), count, &[0.0]);
            let value = match all[..] {
                [one] => Value::Number(one),
                _ => Value::Numbers(all),
            };
            spot.write(d, Some(value));
        },
    )
}

/// The file that a node gets everything from, and a button that opens it.
fn file(work: Work, node: &Node, rows: &mut Rows) {
    let spot = Spot::node(node.id, "file");
    let is_code = node.kind == "code";
    let own = work.open.path();
    let mut files: Vec<String> = work.library.with(|library| {
        let names = library.names().filter(|n| n.ends_with(".wgsl") == is_code);
        names.map(String::from).collect()
    });
    files.retain(|file| Some(file) != own.as_ref());
    let (from, to) = (spot.clone(), spot.clone());
    let pick = work.open.one_of(
        "File of the node",
        files,
        "Nothing",
        move |d| match from.read(d) {
            Some(Value::Text(file)) => Some(file),
            _ => Some(String::new()),
        },
        move |d, file| to.write(d, Some(Value::Text(file))),
    );
    let now = match node.values.get("file") {
        Some(Value::Text(file)) => file.clone(),
        _ => String::new(),
    };
    let mut fields: Vec<_> = pick.map(|pick| (1.0, pick)).into_iter().collect();
    // What a gem has is in no file of the project.
    if work.desk.folder().join(&now).is_file() {
        let open = kit::button(icons::OPEN, "Open this file", move |_| {
            if is_code {
                work.desk.open_code(&now);
            } else {
                work.desk.open(Some(&now));
            }
        });
        fields.push((BUTTON, open));
    }
    rows.push(row("File", fields));
}

/// The inputs of the surface that only matter if it is see-through.
const CLEAR: [&str; 4] = ["through", "bend", "thick", "blur"];

/// Inputs that only matter if another one is more than 0.
const EXTRAS: [(&str, &[&str]); 4] = [
    ("coat", &["coat_roughness"]),
    ("fuzz", &["fuzz_roughness"]),
    ("stretch", &[]),
    ("inside", &["thin"]),
];

fn is_more(value: &Value) -> bool {
    match value {
        Value::Number(number) => *number > 0.0,
        Value::Numbers(all) => all.iter().any(|number| *number > 0.0),
        Value::Text(_) => false,
    }
}

fn node_says_yes(work: Work, id: u64, key: &str) -> bool {
    let spot = Spot::node(id, key);
    work.open.with(|d| spot.read(d)) == Some(Value::Text("yes".into()))
}

/// What the inputs have that nothing leads to.
fn inputs(work: Work, id: u64, kind: &Form, rows: &mut Rows) {
    let linked: Vec<String> = work.with_graph(|g| {
        let links = g.links.iter().filter(|l| l.to.0 == id);
        links.map(|l| l.to.1.clone()).collect()
    });
    // What a surface begins with has everything that is not linked.
    let has_look = linked.iter().any(|key| key == "look");
    for input in &kind.inputs {
        if linked.contains(&input.key) || has_look {
            continue;
        }
        let is_clear = node_says_yes(work, id, "see-through");
        if CLEAR.contains(&&*input.key) && kind.role == Role::Surface && !is_clear {
            continue;
        }
        let main = EXTRAS.iter().find(|(_, with)| with.contains(&&*input.key));
        if let Some((main, _)) = main.filter(|_| matches!(kind.role, Role::Surface | Role::Look)) {
            let value = work.open.with(|d| Spot::node(id, main).read(d));
            if !linked.iter().any(|key| key == main) && !value.as_ref().is_some_and(is_more) {
                continue;
            }
        }
        let spot = Spot::node(id, &input.key);
        let Some(preset) = &input.preset else {
            continue;
        };
        if input.holds == Holds::Texture {
            rows.extend(named(&input.name, picture(work, &spot)));
            continue;
        }
        let default = match preset {
            Value::Number(number) => vec![*number],
            Value::Numbers(all) => all.clone(),
            Value::Text(_) => continue,
        };
        if input.is_color {
            let field = color(work, &input.name, &spot, &default);
            rows.push(row(input.name.clone(), vec![(1.0, field)]));
            continue;
        }
        let wide = match input.holds {
            Holds::Wide(wide) => wide.into(),
            // As many as there are in the file.
            Holds::Fit => match work.open.with(|d| spot.read(d)) {
                Some(Value::Numbers(all)) => all.len(),
                _ => 1,
            },
            Holds::Texture | Holds::Look => continue,
        };
        let fields = fields(work, &input.name, &spot, wide, &default);
        rows.push(row(input.name.clone(), fields));
    }
    if kind.role == Role::Surface {
        for (key, name, about) in [
            (
                "holes",
                "Holes",
                "Nothing is drawn where the opacity is below 0.5",
            ),
            ("both-sides", "Both sides", "It is seen from behind as well"),
            ("see-through", "See-through", "Things behind it are seen"),
            (
                "mirrors",
                "Mirrors what is near",
                "It mirrors what else is in the picture, and not only the sky",
            ),
            (
                "decal",
                "Lies on others",
                "In a box, it covers what is in that, as a sticker or a stain does",
            ),
        ] {
            let (from, to) = (Spot::node(id, key), Spot::node(id, key));
            let switch = work.open.switch(
                about,
                move |d| Some(from.read(d) == Some(Value::Text("yes".into()))),
                move |d, on| to.write(d, on.then(|| Value::Text("yes".into()))),
            );
            rows.extend(named(name, switch));
        }
        if linked.iter().any(|key| key == "moved") {
            let spot = Spot::node(id, "reach");
            let fields = fields(work, "Moves at most, in metres", &spot, 1, &[REACH]);
            rows.push(row("Moves at most", fields));
        }
    }
}

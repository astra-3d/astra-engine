//! What a graph can use besides its own nodes: other graphs, and nodes with own WGSL.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::code::Code;
use crate::nodes::{Holds, LAND_NODE, NodeKind, PAINT_NODE, Role, Unlinked, node_kind};
use crate::{Compiled, Contents, Graph, Mistake, Node, Value, compile};

/// So many files can be based on each other, or be inside of each other.
pub(crate) const DEEP: usize = 8;

/// The key of the coordinates that a graph inside of another one gets.
pub(crate) const UV: &str = "uv";

/// Files that graphs use: other graphs, and WGSL.
///
/// A gem that brings nodes along [gives](crate::Materials::give) them to the one in
/// [`Materials`](crate::Materials).
#[derive(Clone, Debug, Default)]
pub struct Library {
    /// What gems have.
    given: BTreeMap<String, Entry>,
    /// What is in the project.
    files: BTreeMap<String, Entry>,
    /// What the node "By quality" gives.
    pub quality: Quality,
}

/// How much the materials of a game may cost. The node "By quality" goes by it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quality {
    /// For small GPUs.
    Low,
    /// In between.
    Medium,
    /// Everything that a material has.
    #[default]
    High,
}

type Entry = Result<Arc<Item>, Mistake>;

#[derive(Debug)]
pub(crate) enum Item {
    Contents(Contents),
    Code(Code),
}

/// How a node looks from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// What people see.
    pub name: String,
    /// The group in the menu.
    pub group: String,
    /// What it does.
    pub about: String,
    /// What it is to the compiler.
    pub role: Role,
    /// What goes in.
    pub inputs: Vec<Port>,
    /// What comes out.
    pub outputs: Vec<Port>,
}

/// An input or an output of a [`Form`].
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// What the file calls it.
    pub key: String,
    /// What people see.
    pub name: String,
    /// What fits.
    pub holds: Holds,
    /// What it is without a link, if it can be set.
    pub preset: Option<Value>,
    /// Its numbers are a colour.
    pub is_color: bool,
}

impl From<&NodeKind<'_>> for Form {
    fn from(kind: &NodeKind<'_>) -> Self {
        let port = |key: &str, name: &str, holds| Port {
            key: key.into(),
            name: name.into(),
            holds,
            preset: None,
            is_color: false,
        };
        let inputs = kind.inputs.iter().map(|input| Port {
            preset: match input.unlinked {
                Unlinked::Number(number) => Some(Value::Number(number)),
                Unlinked::Numbers(all) => Some(Value::Numbers(all.to_vec())),
                Unlinked::Code(_) | Unlinked::Nothing => None,
            },
            is_color: matches!(kind.role, Role::Surface | Role::Look)
                && ["color", "through", "fuzz", "inside"].contains(&input.key),
            ..port(input.key, input.name, input.holds)
        });
        let outputs = kind.outputs.iter().map(|o| port(o.key, o.name, o.holds));
        Self {
            name: kind.name.into(),
            group: kind.group.into(),
            about: kind.about.into(),
            role: kind.role,
            inputs: inputs.collect(),
            outputs: outputs.collect(),
        }
    }
}

fn read(file: &str, text: &str) -> Entry {
    let is_code = file.ends_with(".wgsl");
    let item = if is_code {
        Item::Code(Code::read(file, text)?)
    } else {
        Item::Contents(Contents::from_json(text)?)
    };
    Ok(Arc::new(item))
}

/// The file of a node that has one.
pub(crate) fn file_of(node: &Node) -> Option<&str> {
    if !matches!(node.kind.as_str(), "part" | "code") {
        return None;
    }
    match node.values.get("file") {
        Some(Value::Text(file)) if !file.is_empty() => Some(file),
        _ => None,
    }
}

/// The name of a node that has one.
pub(crate) fn name_of(node: &Node) -> &str {
    match node.values.get("name") {
        Some(Value::Text(name)) => name.trim(),
        _ => "",
    }
}

/// What a graph calls an output of its node "Paint" or "Land".
pub(crate) fn own_name<'a>(node: &'a Node, output: &str) -> Option<&'a str> {
    match node.values.get(output) {
        Some(Value::Text(name)) if !name.trim().is_empty() => Some(name.trim()),
        _ => None,
    }
}

/// Nodes of a graph from top to bottom, as their ports are.
fn from_the_top(graph: &Graph) -> Vec<&Node> {
    let mut nodes: Vec<_> = graph.nodes.iter().collect();
    nodes.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]).then(a.id.cmp(&b.id)));
    nodes
}

/// How many numbers a node has that says what comes from outside.
pub(crate) fn width_of(node: &Node) -> u8 {
    match node.values.get("value") {
        Some(Value::Numbers(all)) => all.len().clamp(1, 4) as u8,
        _ => 1,
    }
}

impl Library {
    /// Puts in what a gem has. Its name is like a path that no project has, such as
    /// `water/foam.wgsl`.
    pub(crate) fn give(&mut self, name: &str, text: &str) {
        self.given.insert(name.to_owned(), read(name, text));
    }

    /// Puts a file in, by its path in the project.
    pub fn put(&mut self, file: &str, text: &str) {
        self.files.insert(file.to_owned(), read(file, text));
    }

    /// Puts in what somebody has not saved yet.
    pub(crate) fn put_contents(&mut self, file: &str, contents: Contents) {
        let item = Arc::new(Item::Contents(contents));
        self.files.insert(file.to_owned(), Ok(item));
    }

    pub(crate) fn has(&self, file: &str) -> bool {
        self.files.contains_key(file)
    }

    /// Takes the files of the project out. What gems have stays.
    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// The names of what gems have, and the files that were put in.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.given
            .keys()
            .chain(self.files.keys())
            .map(String::as_str)
    }

    /// What is wrong with a file, if it cannot be used.
    pub fn mistake(&self, file: &str) -> Option<&Mistake> {
        self.entry(file)?.as_ref().err()
    }

    fn entry(&self, file: &str) -> Option<&Entry> {
        self.given.get(file).or_else(|| self.files.get(file))
    }

    pub(crate) fn item(&self, file: &str) -> Result<&Item, Mistake> {
        match self.entry(file) {
            Some(Ok(item)) => Ok(item),
            Some(Err(mistake)) => Err(Mistake {
                node: None,
                text: format!("{file}: {mistake}"),
            }),
            None => Err(Mistake {
                node: None,
                text: format!("{file} is not there"),
            }),
        }
    }

    /// Reads the files that a graph needs, and those that they need, with `read` if they are not
    /// known. Returns all of them that are in the project.
    pub fn gather(
        &mut self,
        graph: &Graph,
        mut read: impl FnMut(&str) -> Result<String, String>,
    ) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut open: Vec<String> = Vec::new();
        let needs = |graph: &Graph, open: &mut Vec<String>| {
            open.extend(graph.nodes.iter().filter_map(file_of).map(String::from));
        };
        needs(graph, &mut open);
        while let Some(file) = open.pop() {
            if !self.given.contains_key(&file) {
                if !found.insert(file.clone()) {
                    continue;
                }
                if !self.files.contains_key(&file) {
                    match read(&file) {
                        Ok(text) => self.put(&file, &text),
                        Err(text) => {
                            let mistake = Mistake { node: None, text };
                            self.files.insert(file.clone(), Err(mistake));
                        }
                    }
                }
            }
            if let Some(Ok(item)) = self.entry(&file)
                && let Item::Contents(contents) = &**item
            {
                match contents {
                    Contents::Graph(graph) => needs(graph, &mut open),
                    Contents::Look(look) => open.push(look.from.clone()),
                }
            }
        }
        found
    }

    /// The graph that a file leads to, with the values of the files on the way.
    pub(crate) fn graph(&self, file: &str) -> Result<(&Graph, BTreeMap<&str, &Value>), Mistake> {
        let mut values = BTreeMap::new();
        let mut at = file;
        for _ in 0..DEEP {
            match self.item(at)? {
                Item::Contents(Contents::Graph(graph)) => return Ok((graph, values)),
                Item::Contents(Contents::Look(look)) => {
                    for (name, value) in &look.values {
                        values.entry(name.as_str()).or_insert(value);
                    }
                    at = &look.from;
                }
                Item::Code(_) => {
                    let text = format!("{at} is WGSL and no graph");
                    return Err(Mistake { node: None, text });
                }
            }
        }
        Err(Mistake {
            node: None,
            text: format!("{file} is based on itself, or on too many others"),
        })
    }

    /// How a node looks from outside. None if there is no such kind, or its file cannot be used.
    pub fn form(&self, node: &Node) -> Option<Form> {
        let kind = node_kind(&node.kind)?;
        let mut form = Form::from(kind);
        match kind.role {
            Role::Taken => form.outputs[0].holds = Holds::Wide(width_of(node)),
            _ if [PAINT_NODE, LAND_NODE].contains(&kind.key) => {
                for output in &mut form.outputs {
                    if let Some(name) = own_name(node, &output.key) {
                        output.name = name.to_owned();
                    }
                }
            }
            Role::Part | Role::Code => {
                let Some(file) = file_of(node) else {
                    return Some(form);
                };
                return self.form_of(file);
            }
            _ => {}
        }
        Some(form)
    }

    /// The same for a node that has this file.
    pub fn form_of(&self, file: &str) -> Option<Form> {
        let stem = file.rsplit('/').next().unwrap_or(file);
        let stem = stem.split('.').next().unwrap_or(stem);
        if let Item::Code(code) = self.item(file).ok()? {
            let (inputs, outputs) = (code.inputs(), code.outputs());
            let kind = NodeKind {
                name: &code.name,
                about: &code.about,
                inputs: &inputs,
                outputs: &outputs,
                ..*node_kind("code")?
            };
            return Some(Form::from(&kind));
        }
        let (graph, values) = self.graph(file).ok()?;
        let mut inputs: Vec<Port> = Vec::new();
        let mut outputs = Vec::new();
        for node in from_the_top(graph) {
            let Some(kind) = node_kind(&node.kind) else {
                continue;
            };
            let port = |key: &str, name: &str, holds| Port {
                key: key.into(),
                name: name.into(),
                holds,
                preset: None,
                is_color: false,
            };
            let name = name_of(node);
            match kind.role {
                Role::Parameter | Role::Taken => {
                    if name.is_empty() || inputs.iter().any(|i| i.key == name) {
                        continue;
                    }
                    let holds = match kind.role {
                        Role::Taken => Holds::Wide(width_of(node)),
                        _ => kind.outputs[0].holds,
                    };
                    let own = values.get(name).copied().or(node.values.get("value"));
                    let none = match (holds, kind.key) {
                        (Holds::Texture, _) => Value::Text(String::new()),
                        (_, "own-color") => Value::Number(1.0),
                        _ => Value::Number(0.0),
                    };
                    inputs.push(Port {
                        preset: Some(own.cloned().unwrap_or(none)),
                        is_color: kind.key == "own-color",
                        ..port(name, name, holds)
                    });
                }
                Role::Surface => {
                    let moved = port(crate::nodes::MOVED, "Moved by", Holds::Wide(3));
                    outputs.splice(0..0, [port("look", "Look", Holds::Look), moved]);
                }
                Role::Given if !name.is_empty() => {
                    outputs.push(port(name, name, self.given_by(graph, node.id, 0)));
                }
                _ => {}
            }
        }
        if !inputs.iter().any(|input| input.key == UV) {
            let coordinates = Port {
                key: UV.into(),
                name: "Coordinates".into(),
                holds: Holds::Wide(2),
                preset: None,
                is_color: false,
            };
            inputs.insert(0, coordinates);
        }
        let is_material = outputs.first().is_some_and(|o| o.key == "look");
        Some(Form {
            name: stem.into(),
            group: if is_material {
                "Materials"
            } else {
                "Own parts"
            }
            .into(),
            about: self.about(graph),
            role: Role::Part,
            inputs,
            outputs,
        })
    }

    /// The first note of a graph says what it is for.
    fn about(&self, graph: &Graph) -> String {
        let first = graph
            .notes
            .iter()
            .min_by(|a, b| a.at[1].total_cmp(&b.at[1]));
        first.map_or(String::new(), |note| note.text.clone())
    }

    /// What leads to an output of a graph: a look, or numbers of any kind.
    fn given_by(&self, graph: &Graph, id: u64, deep: usize) -> Holds {
        let link = graph.links.iter().find(|link| link.to.0 == id);
        let from = link.and_then(|link| Some((graph.node(link.from.0)?, &link.from.1)));
        let Some((node, key)) = from.filter(|_| deep < DEEP) else {
            return Holds::Fit;
        };
        let holds = match (node_kind(&node.kind).map(|k| k.role), file_of(node)) {
            (Some(Role::Part), Some(file)) => {
                let Ok((inner, _)) = self.graph(file) else {
                    return Holds::Fit;
                };
                if key == "look" {
                    return Holds::Look;
                }
                let given = |n: &&Node| n.kind == "output" && name_of(n) == key;
                let given = inner.nodes.iter().find(given);
                return given.map_or(Holds::Fit, |n| self.given_by(inner, n.id, deep + 1));
            }
            _ => self.form(node).and_then(|form| {
                let output = form.outputs.iter().find(|o| o.key == *key)?;
                Some(output.holds)
            }),
        };
        holds.unwrap_or(Holds::Fit)
    }

    /// [`compile`](crate::compile) for a graph that uses other files.
    ///
    /// # Errors
    ///
    /// Tells the first mistake that keeps it from being drawn.
    pub fn compile(&self, graph: &Graph) -> Result<Compiled, Mistake> {
        compile::write(graph, self, false)
    }
}
